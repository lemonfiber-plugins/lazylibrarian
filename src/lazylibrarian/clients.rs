//! LazyLibrarian's download clients: the one `SABnzbd`, the one `NZBGet` and the one
//! qBittorrent its configuration holds, each answering by the protocol it is spoken to in,
//! and each set through the API's own reading and writing of its configuration.

use lemonfiber_ports::service::{Category, Credential, DownloadClient, Failure, RegisteredClient};

use super::{unsupported, LazyLibrarian};

const WRITE: &str = "writeCFG";

/// The field LazyLibrarian names a client's category by, the one field of a client it lets
/// be set alone.
const CATEGORY: &str = "category";

/// How a curator's own name for its category field ends.
const CATEGORY_SUFFIX: &str = "Category";

const ON: &str = "1";

const OFF: &str = "0";

const UNSET: &str = "";

const SCHEMES: [&str; 2] = ["http://", "https://"];

const USENET_GROUP: &str = "USENET";

const TORRENT_GROUP: &str = "TORRENT";

const SABNZBD_SWITCH: &str = "NZB_DOWNLOADER_SABNZBD";

const NZBGET_SWITCH: &str = "NZB_DOWNLOADER_NZBGET";

const QBITTORRENT_SWITCH: &str = "TOR_DOWNLOADER_QBITTORRENT";

/// Every switch sending LazyLibrarian's Usenet downloads to a client of that kind.
const USENET_SWITCHES: [&str; 4] = [
    SABNZBD_SWITCH,
    NZBGET_SWITCH,
    "NZB_DOWNLOADER_SYNOLOGY",
    "NZB_DOWNLOADER_BLACKHOLE",
];

/// Every switch sending LazyLibrarian's torrents to a client of that kind.
const TORRENT_SWITCHES: [&str; 7] = [
    "TOR_DOWNLOADER_BLACKHOLE",
    "TOR_DOWNLOADER_UTORRENT",
    "TOR_DOWNLOADER_RTORRENT",
    QBITTORRENT_SWITCH,
    "TOR_DOWNLOADER_TRANSMISSION",
    "TOR_DOWNLOADER_SYNOLOGY",
    "TOR_DOWNLOADER_DELUGE",
];

/// Whether LazyLibrarian holds a client switched on for Usenet downloads, and for torrents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Downloads {
    pub(super) usenet: bool,
    pub(super) torrent: bool,
}

/// One of the download clients LazyLibrarian's configuration holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Sabnzbd,
    Nzbget,
    Qbittorrent,
}

/// Where in LazyLibrarian's configuration one setting of a client is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Setting {
    group: &'static str,
    name: &'static str,
}

const DOWNLOADS_THROUGH: &str =
    "LazyLibrarian downloads through SABnzbd, NZBGet or qBittorrent alone";

const NO_SUCH_CLIENT: &str = "LazyLibrarian holds no such download client";

const SETS_CATEGORY_ALONE: &str = "LazyLibrarian sets only the category of a download client";

impl Slot {
    const ALL: [Self; 3] = [Self::Sabnzbd, Self::Nzbget, Self::Qbittorrent];

    const fn id(self) -> &'static str {
        match self {
            Self::Sabnzbd => "sabnzbd",
            Self::Nzbget => "nzbget",
            Self::Qbittorrent => "qbittorrent",
        }
    }

    fn named(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| slot.id() == id)
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Sabnzbd => "SABnzbd",
            Self::Nzbget => "NZBGet",
            Self::Qbittorrent => "qBittorrent",
        }
    }

    /// What is said of a client handed over with another credential than it signs in with.
    const fn signs_in(self) -> &'static str {
        match self {
            Self::Sabnzbd => "LazyLibrarian signs in to SABnzbd with an API key alone",
            Self::Nzbget => "LazyLibrarian signs in to NZBGet with a username and password alone",
            Self::Qbittorrent => {
                "LazyLibrarian signs in to qBittorrent with a username and password alone"
            }
        }
    }

    const fn group(self) -> &'static str {
        match self {
            Self::Sabnzbd => "SABnzbd",
            Self::Nzbget => "NZBGet",
            Self::Qbittorrent => "QBITTORRENT",
        }
    }

    const fn at(self, name: &'static str) -> Setting {
        Setting {
            group: self.group(),
            name,
        }
    }

    /// Whether LazyLibrarian downloads through it.
    const fn switch(self) -> Setting {
        match self {
            Self::Sabnzbd => Setting {
                group: USENET_GROUP,
                name: SABNZBD_SWITCH,
            },
            Self::Nzbget => Setting {
                group: USENET_GROUP,
                name: NZBGET_SWITCH,
            },
            Self::Qbittorrent => Setting {
                group: TORRENT_GROUP,
                name: QBITTORRENT_SWITCH,
            },
        }
    }

    const fn host(self) -> Setting {
        self.at(match self {
            Self::Sabnzbd => "SAB_HOST",
            Self::Nzbget => "NZBGET_HOST",
            Self::Qbittorrent => "QBITTORRENT_HOST",
        })
    }

    const fn port(self) -> Setting {
        self.at(match self {
            Self::Sabnzbd => "SAB_PORT",
            Self::Nzbget => "NZBGET_PORT",
            Self::Qbittorrent => "QBITTORRENT_PORT",
        })
    }

    const fn category(self) -> Setting {
        self.at(match self {
            Self::Sabnzbd => "SAB_CAT",
            Self::Nzbget => "NZBGET_CATEGORY",
            Self::Qbittorrent => "QBITTORRENT_LABEL",
        })
    }

    /// Every setting holding what it signs in with.
    const fn secrets(self) -> &'static [&'static str] {
        match self {
            Self::Sabnzbd => &["SAB_API"],
            Self::Nzbget => &["NZBGET_USER", "NZBGET_PASS"],
            Self::Qbittorrent => &["QBITTORRENT_USER", "QBITTORRENT_PASS"],
        }
    }
}

/// The host `held` names, without the scheme LazyLibrarian adds where it names none.
fn bare(held: &str) -> &str {
    let held = held.trim_end_matches('/');
    SCHEMES
        .iter()
        .find_map(|scheme| held.strip_prefix(scheme))
        .unwrap_or(held)
}

/// The slot `client` is held in and every setting that holds it there, with its value.
fn told(client: &DownloadClient) -> Result<(Slot, Vec<(Setting, String)>), Failure> {
    let protocol = &client.protocol.0;
    let Some(slot) = Slot::named(protocol) else {
        return Err(unsupported(DOWNLOADS_THROUGH));
    };
    let signed_in: Vec<String> = match (slot, &client.credential) {
        (Slot::Sabnzbd, Credential::ApiKey(key)) => vec![key.clone()],
        (Slot::Nzbget | Slot::Qbittorrent, Credential::UserPass { username, password }) => {
            vec![username.clone(), password.clone()]
        }
        _ => return Err(unsupported(slot.signs_in())),
    };
    let mut told = vec![
        (slot.host(), client.host.clone()),
        (slot.port(), client.port.to_string()),
        (slot.category(), client.category.value.clone()),
    ];
    told.extend(
        slot.secrets()
            .iter()
            .map(|name| slot.at(name))
            .zip(signed_in),
    );
    told.push((slot.switch(), ON.to_owned()));
    Ok((slot, told))
}

impl LazyLibrarian {
    async fn held(&self, setting: Setting) -> Result<String, Failure> {
        self.configured(setting.group, setting.name)
            .await?
            .map_err(|said| self.not_done(&said))
    }

    async fn set(&self, settings: &[(Setting, String)]) -> Result<(), Failure> {
        for (setting, value) in settings {
            self.done(
                WRITE,
                &[
                    ("name", setting.name),
                    ("group", setting.group),
                    ("value", value),
                ],
            )
            .await?;
        }
        Ok(())
    }

    /// Whether LazyLibrarian downloads through `slot`, set at an address.
    async fn holds(&self, slot: Slot) -> Result<Option<RegisteredClient>, Failure> {
        if self.held(slot.switch()).await? != ON {
            return Ok(None);
        }
        let host = self.held(slot.host()).await?;
        let host = bare(&host);
        let port = self
            .held(slot.port())
            .await?
            .parse::<u16>()
            .unwrap_or_default();
        if host.is_empty() || port == 0 {
            return Ok(None);
        }
        Ok(Some(RegisteredClient {
            id: slot.id().to_owned(),
            host: host.to_owned(),
            port,
            category: Some(Category {
                field: CATEGORY.to_owned(),
                value: self.held(slot.category()).await?,
            }),
            completed: None,
        }))
    }

    fn slot(&self, id: &str) -> Result<Slot, Failure> {
        Slot::named(id).ok_or_else(|| self.endpoint.refused_itself(NO_SUCH_CLIENT))
    }

    pub(super) async fn register(&self, client: &DownloadClient) -> Result<(), Failure> {
        let (_, told) = told(client)?;
        self.set(&told).await
    }

    pub(super) async fn update(&self, id: &str, client: &DownloadClient) -> Result<(), Failure> {
        let held = self.slot(id)?;
        let (slot, told) = told(client)?;
        if slot != held {
            return Err(self.endpoint.refused_in_parts(&[
                "LazyLibrarian holds its ",
                slot.name(),
                " client as ",
                slot.id(),
                " alone",
            ]));
        }
        self.set(&told).await
    }

    pub(super) async fn set_field(
        &self,
        id: &str,
        field: &str,
        value: Option<&str>,
    ) -> Result<(), Failure> {
        let slot = self.slot(id)?;
        if field != CATEGORY && !field.ends_with(CATEGORY_SUFFIX) {
            return Err(unsupported(SETS_CATEGORY_ALONE));
        }
        if self.holds(slot).await?.is_none() {
            return Err(self.endpoint.refused_in_parts(&[
                "LazyLibrarian holds no ",
                slot.name(),
                " to set the category of",
            ]));
        }
        self.set(&[(slot.category(), value.unwrap_or(UNSET).to_owned())])
            .await
    }

    pub(super) async fn forget(&self, id: &str) -> Result<(), Failure> {
        let Some(slot) = Slot::named(id) else {
            return Ok(());
        };
        let mut unset = vec![
            (slot.switch(), OFF.to_owned()),
            (slot.host(), UNSET.to_owned()),
        ];
        unset.extend(
            slot.secrets()
                .iter()
                .map(|name| (slot.at(name), UNSET.to_owned())),
        );
        self.set(&unset).await
    }

    /// Whether any of `switches` in `group` is on.
    async fn any_on(
        &self,
        group: &'static str,
        switches: &[&'static str],
    ) -> Result<bool, Failure> {
        for name in switches {
            if self.held(Setting { group, name }).await? == ON {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Which kinds of download LazyLibrarian holds a client switched on for.
    pub(super) async fn downloads(&self) -> Result<Downloads, Failure> {
        Ok(Downloads {
            usenet: self.any_on(USENET_GROUP, &USENET_SWITCHES).await?,
            torrent: self.any_on(TORRENT_GROUP, &TORRENT_SWITCHES).await?,
        })
    }

    pub(super) async fn held_clients(&self) -> Result<Vec<RegisteredClient>, Failure> {
        let mut held = Vec::new();
        for slot in Slot::ALL {
            held.extend(self.holds(slot).await?);
        }
        Ok(held)
    }
}

#[cfg(test)]
mod tests;

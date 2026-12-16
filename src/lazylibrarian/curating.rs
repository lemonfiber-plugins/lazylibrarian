//! `library.curate` as LazyLibrarian answers it: who it is, whether it wants anything, the
//! books it holds, and how many search providers it searches; and every operation its API
//! has no equivalent for, answered unsupported.

use async_trait::async_trait;
use lemonfiber_ports::media::{Format, Kind, TitleKind};
use lemonfiber_ports::service::{
    AddPlan, Added, Carried, Carrying, Catalogue, CatalogueEntry, ClientProbe, CuratedTitle,
    CustomFormats, CutoffUnmet, DownloadClient, Downloading, Failure, FoundItem, Fulfilling,
    Grabbed, Heard, Identity, Importing, ItemPart, Maintenance, Matched, MusicQuality, Pipeline,
    QualityProfile, QualityReleases, Queue, QueueItem, Queues, Record, Recounting,
    RegisteredClient, RegisteredFolder, ReleaseProbe, RootFolder, Scored, StuckItem, TitleRequest,
    TraceEvent,
};
use lemonfiber_ports::Client;
use serde_json::Value;

use super::wire::Held;
use super::{unsupported, LazyLibrarian};
use crate::adapter::UPSTREAM;

pub(super) const BOOKS: &str = "getAllBooks";

const PROVIDERS: &str = "listProviders";

const ENABLED: &str = "ENABLED";

const SWITCHED_ON: &str = "1";

const WANTED: &str = "Wanted";

const ONE: &str = "1";

const NUMBERED_TITLE: i64 = 0;

pub(super) const BOOKS_ALONE: &str =
    "LazyLibrarian curates books, which no kind of media this asks about is";

const NO_CLIENTS: &str =
    "LazyLibrarian's API registers, lists, changes and tests no download client";

const NO_FOLDERS: &str = "LazyLibrarian's API registers and lists no root folder";

const NO_PROFILES: &str = "LazyLibrarian holds no quality profiles";

const NO_FORMATS: &str = "LazyLibrarian holds no custom formats";

const NO_UPGRADES: &str = "LazyLibrarian holds no quality cutoff to upgrade a book to";

const NO_HARDLINKS: &str = "LazyLibrarian's API says nothing of whether it imports by hard link";

const NO_RECORDS: &str = "LazyLibrarian carries no records to or from another curator";

const NO_MUSIC: &str = "LazyLibrarian files no music";

const NO_QUEUE: &str = "LazyLibrarian's API answers no queue of the downloads it tracks";

const NO_RELEASES: &str = "LazyLibrarian's API answers no release it would grab";

const NOT_RECOUNTED: &str = "LazyLibrarian posts nothing it does to an address";

const NO_NUMBERS: &str =
    "LazyLibrarian names each book by its metadata source's id, which is no number this asks by";

impl LazyLibrarian {
    pub(super) async fn shelf(&self, fields: &[(&str, &str)]) -> Result<Vec<Held>, Failure> {
        self.read(BOOKS, fields).await
    }

    async fn wants(&self, field: &str) -> Result<bool, Failure> {
        Ok(!self
            .shelf(&[(field, WANTED), ("limit", ONE)])
            .await?
            .is_empty())
    }
}

fn switched_on(provider: &Value) -> bool {
    match provider.get(ENABLED) {
        Some(Value::Bool(enabled)) => *enabled,
        Some(Value::String(enabled)) => enabled == SWITCHED_ON,
        _ => false,
    }
}

fn books_alone(kind: TitleKind) -> Result<(), Failure> {
    if kind == TitleKind::Books {
        Ok(())
    } else {
        Err(unsupported(BOOKS_ALONE))
    }
}

fn curated(held: Held) -> CuratedTitle {
    CuratedTitle {
        reference: NUMBERED_TITLE,
        id: None,
        year: held.year().map(u32::from),
        monitored: held.asked(),
        files: held.files(),
        title: held.book_name,
        seasons: Vec::new(),
    }
}

#[async_trait]
impl Client for LazyLibrarian {
    async fn identity(&self) -> Result<Identity, Failure> {
        Ok(Identity {
            name: UPSTREAM.to_owned(),
            version: self.version().await?,
        })
    }

    async fn register_download_client(&self, _client: &DownloadClient) -> Result<(), Failure> {
        Err(unsupported(NO_CLIENTS))
    }

    async fn update_download_client(
        &self,
        _id: &str,
        _client: &DownloadClient,
    ) -> Result<(), Failure> {
        Err(unsupported(NO_CLIENTS))
    }

    async fn set_client_field(
        &self,
        _id: &str,
        _field: &str,
        _value: Option<&str>,
    ) -> Result<(), Failure> {
        Err(unsupported(NO_CLIENTS))
    }

    async fn forget_download_client(&self, _id: &str) -> Result<(), Failure> {
        Err(unsupported(NO_CLIENTS))
    }

    async fn test_download_clients(&self) -> Result<Vec<ClientProbe>, Failure> {
        Err(unsupported(NO_CLIENTS))
    }

    async fn register_root_folder(&self, _folder: &RootFolder) -> Result<(), Failure> {
        Err(unsupported(NO_FOLDERS))
    }

    async fn root_folders(&self) -> Result<Vec<RegisteredFolder>, Failure> {
        Err(unsupported(NO_FOLDERS))
    }

    async fn download_clients(&self) -> Result<Vec<RegisteredClient>, Failure> {
        Err(unsupported(NO_CLIENTS))
    }

    async fn quality_profiles(&self) -> Result<Vec<QualityProfile>, Failure> {
        Err(unsupported(NO_PROFILES))
    }
}

#[async_trait]
impl Catalogue for LazyLibrarian {
    async fn lookup(&self, _kind: Kind, _term: &str) -> Result<Vec<CatalogueEntry>, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn add_plan(&self, _kind: Kind) -> Result<AddPlan, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn add(
        &self,
        _kind: Kind,
        _entry: &CatalogueEntry,
        _plan: &AddPlan,
    ) -> Result<Added, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn indexer_count(&self) -> Result<usize, Failure> {
        let listed: serde_json::Map<String, Value> = self.read(PROVIDERS, &[]).await?;
        Ok(listed
            .values()
            .filter_map(Value::as_array)
            .flatten()
            .filter(|provider| switched_on(provider))
            .count())
    }
}

#[async_trait]
impl Maintenance for LazyLibrarian {
    async fn search_upgrades(&self, _kind: TitleKind) -> Result<(), Failure> {
        Err(unsupported(NO_UPGRADES))
    }

    async fn wanting(&self) -> Result<bool, Failure> {
        Ok(self.wants("status").await? || self.wants("audiostatus").await?)
    }

    async fn cutoff_unmet(&self, _kind: TitleKind) -> Result<CutoffUnmet, Failure> {
        Err(unsupported(NO_UPGRADES))
    }
}

#[async_trait]
impl CustomFormats for LazyLibrarian {
    async fn custom_formats(&self) -> Result<Scored, Failure> {
        Err(unsupported(NO_FORMATS))
    }

    async fn remove_custom_format(&self, _id: u32) -> Result<(), Failure> {
        Err(unsupported(NO_FORMATS))
    }

    async fn matched(&self, _release: &str) -> Result<Matched, Failure> {
        Err(unsupported(NO_FORMATS))
    }
}

#[async_trait]
impl Importing for LazyLibrarian {
    async fn hardlinks(&self) -> Result<bool, Failure> {
        Err(unsupported(NO_HARDLINKS))
    }

    async fn set_hardlinks(&self, _hardlink: bool) -> Result<(), Failure> {
        Err(unsupported(NO_HARDLINKS))
    }
}

#[async_trait]
impl Carrying for LazyLibrarian {
    async fn records(&self, _kind: Record) -> Result<Vec<Carried>, Failure> {
        Err(unsupported(NO_RECORDS))
    }

    async fn carry(&self, _kind: Record, _item: &Carried) -> Result<(), Failure> {
        Err(unsupported(NO_RECORDS))
    }
}

#[async_trait]
impl Queues for LazyLibrarian {
    async fn queue(&self) -> Result<Queue, Failure> {
        Err(unsupported(NO_QUEUE))
    }
}

#[async_trait]
impl QualityReleases for LazyLibrarian {
    async fn probe_releases(&self, _kind: TitleKind) -> Result<ReleaseProbe, Failure> {
        Err(unsupported(NO_RELEASES))
    }
}

#[async_trait]
impl MusicQuality for LazyLibrarian {
    async fn apply_music_format(&self, _format: Format) -> Result<(), Failure> {
        Err(unsupported(NO_MUSIC))
    }
}

#[async_trait]
impl Pipeline for LazyLibrarian {
    async fn library(&self, _kind: TitleKind) -> Result<Vec<FoundItem>, Failure> {
        Err(unsupported(NO_NUMBERS))
    }

    async fn find_items(&self, _kind: TitleKind, _term: &str) -> Result<Vec<FoundItem>, Failure> {
        Err(unsupported(NO_NUMBERS))
    }

    async fn item_history(&self, _kind: TitleKind, _id: i64) -> Result<Vec<TraceEvent>, Failure> {
        Err(unsupported(NO_NUMBERS))
    }

    async fn item_queue(&self, _kind: TitleKind, _id: i64) -> Result<Vec<QueueItem>, Failure> {
        Err(unsupported(NO_NUMBERS))
    }

    async fn item_parts(
        &self,
        _kind: TitleKind,
        _id: i64,
        _season: Option<u32>,
    ) -> Result<Vec<ItemPart>, Failure> {
        Err(unsupported(NO_NUMBERS))
    }

    async fn stuck_items(&self, _kind: TitleKind) -> Result<Vec<StuckItem>, Failure> {
        Err(unsupported(NO_NUMBERS))
    }
}

#[async_trait]
impl Fulfilling for LazyLibrarian {
    async fn catalogued(
        &self,
        _kind: Kind,
        _reference: i64,
    ) -> Result<Option<CuratedTitle>, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn titles(&self, kind: TitleKind) -> Result<Vec<CuratedTitle>, Failure> {
        books_alone(kind)?;
        Ok(self.shelf(&[]).await?.into_iter().map(curated).collect())
    }

    async fn held_title(&self, _kind: Kind, _id: i64) -> Result<Option<CuratedTitle>, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn request(&self, _kind: Kind, _request: &TitleRequest) -> Result<CuratedTitle, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn search(&self, _kind: TitleKind, _id: i64) -> Result<(), Failure> {
        Err(unsupported(NO_NUMBERS))
    }

    async fn remove(&self, _kind: Kind, _id: i64) -> Result<(), Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn downloading(&self, _kind: TitleKind) -> Result<Vec<Downloading>, Failure> {
        Err(unsupported(NO_NUMBERS))
    }

    async fn unqueue(
        &self,
        _kind: TitleKind,
        _id: i64,
        _blocklist: bool,
    ) -> Result<String, Failure> {
        Err(unsupported(NO_NUMBERS))
    }

    async fn grab(&self, _kind: TitleKind, _id: i64, _release: &str) -> Result<Grabbed, Failure> {
        Err(unsupported(NO_NUMBERS))
    }
}

#[async_trait]
impl Recounting for LazyLibrarian {
    async fn events(
        &self,
        _address: Option<&str>,
        _pin: Option<&str>,
        _key: Option<&str>,
        _every: Option<u32>,
    ) -> Result<Option<Heard>, Failure> {
        Err(unsupported(NOT_RECOUNTED))
    }
}

#[cfg(test)]
mod tests;

//! The aggregators LazyLibrarian searches through, as providers of its own: each indexer a
//! Prowlarr holds enabled, of a kind LazyLibrarian holds a download client for, as a
//! Newznab or Torznab provider reached through that Prowlarr, and an `NZBHydra2` as one
//! Newznab provider. Each is named so this adapter tells its own providers from the
//! operator's, and only its own are ever changed.
//!
//! Only an aggregator lemonfiber handed this adapter is ever read, with the key it was
//! handed: what LazyLibrarian's providers say is never followed, so whoever can change a
//! provider there chooses no host this adapter calls and is sent no key.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_adapter_kit::endpoint::Endpoint;
use lemonfiber_adapter_kit::presented;
use lemonfiber_ports::http::{Method, Request};
use lemonfiber_ports::service::{AggregatorAt, Failure, KnownAggregator, PullsIndexers};
use serde::Deserialize;

use super::clients::Downloads;
use super::{unsupported, Envelope, LazyLibrarian};

const LISTED: &str = "listNabProviders";

const ADD: &str = "addProvider";

const CHANGE: &str = "changeProvider";

const DELETE: &str = "delProvider";

const SERVARR: &str = "servarr";

const NZBHYDRA2: &str = "nzbhydra2";

const READS: &str = "LazyLibrarian reads its indexers from Prowlarr, in the servarr API, and \
                     NZBHydra2";

/// What the aggregator read in the servarr API is blamed as.
const PROWLARR: &str = "prowlarr";

const INDEXERS: &str = "/api/v1/indexer";

const KEY_HEADER: &str = "X-Api-Key";

const NEWZNAB_PATH: &str = "/api";

/// What every provider this adapter adds says after its name, before what it reads.
const MARK: &str = " (lemonfiber";

const VIA: &str = " via ";

const NUMBERED: &str = " #";

const CLOSE: &str = ")";

const ON: &str = "1";

const USENET: &str = "usenet";

const TORRENT: &str = "torrent";

/// Every aggregator lemonfiber handed this adapter since it started, by where it is reached.
#[derive(Default)]
pub(super) struct Handed(Mutex<BTreeMap<String, AggregatorAt>>);

impl Handed {
    fn hand(&self, base: &str, aggregator: &AggregatorAt) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(base.to_owned(), aggregator.clone());
    }

    fn all(&self) -> BTreeMap<String, AggregatorAt> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The kind of provider LazyLibrarian holds one in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Newznab,
    Torznab,
}

impl Kind {
    const fn provider_type(self) -> &'static str {
        match self {
            Self::Newznab => "newznab",
            Self::Torznab => "torznab",
        }
    }
}

/// Where a provider this adapter added reads from: a Prowlarr's indexer by its id, or an
/// `NZBHydra2` whole.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Indexer { aggregator: String, id: i64 },
    Hydra,
}

/// One provider as LazyLibrarian should hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Provider {
    kind: Kind,
    name: String,
    host: String,
    key: String,
}

/// A provider this adapter added, read back, with the aggregator it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Own {
    provider: Provider,
    base: String,
    source: Source,
}

#[derive(Deserialize)]
struct Listed {
    #[serde(rename = "Newznabs", default)]
    newznabs: Vec<Entry>,
    #[serde(rename = "Torznabs", default)]
    torznabs: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Host", default)]
    host: String,
    #[serde(rename = "Apikey", default)]
    key: String,
}

#[derive(Deserialize)]
struct Indexer {
    id: i64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    enable: bool,
    #[serde(default)]
    protocol: String,
}

/// The name of the provider reading `source` from the aggregator `aggregator`, the
/// indexer it reads named `indexer`.
fn named(indexer: &str, source: &Source) -> String {
    match source {
        Source::Indexer { aggregator, id } => {
            format!("{indexer}{MARK}{VIA}{aggregator}{NUMBERED}{id}{CLOSE}")
        }
        Source::Hydra => format!("{indexer}{MARK}{CLOSE}"),
    }
}

/// What a provider named `name` reads, where this adapter added it.
fn source_of(name: &str) -> Option<Source> {
    let held = name.strip_suffix(CLOSE)?;
    let (_, said) = held.rsplit_once(MARK)?;
    if said.is_empty() {
        return Some(Source::Hydra);
    }
    let (aggregator, id) = said.strip_prefix(VIA)?.rsplit_once(NUMBERED)?;
    let id = id
        .parse::<i64>()
        .ok()
        .filter(|_| id.bytes().all(|byte| byte.is_ascii_digit()))?;
    Some(Source::Indexer {
        aggregator: aggregator.to_owned(),
        id,
    })
}

/// The aggregator a provider at `host` reading `source` is reached at.
fn base_of<'a>(host: &'a str, source: &Source) -> Option<&'a str> {
    let reached = host.strip_suffix(NEWZNAB_PATH)?;
    match source {
        Source::Indexer { id, .. } => reached.strip_suffix(&format!("/{id}")),
        Source::Hydra => Some(reached),
    }
}

/// `entries` of `kind` this adapter added.
fn owned(entries: Vec<Entry>, kind: Kind) -> impl Iterator<Item = Own> {
    entries.into_iter().filter_map(move |entry| {
        presented(&entry.key);
        let source = source_of(&entry.name)?;
        let base = base_of(&entry.host, &source)?.to_owned();
        Some(Own {
            provider: Provider {
                kind,
                name: entry.name,
                host: entry.host,
                key: entry.key,
            },
            base,
            source,
        })
    })
}

/// The kind of provider an indexer of `protocol` is held in, where LazyLibrarian holds a
/// client for it.
fn kind_for(protocol: &str, downloads: Downloads) -> Option<Kind> {
    match protocol {
        USENET if downloads.usenet => Some(Kind::Newznab),
        TORRENT if downloads.torrent => Some(Kind::Torznab),
        _ => None,
    }
}

impl LazyLibrarian {
    async fn own_providers(&self) -> Result<Vec<Own>, Failure> {
        let answered: Envelope = self.read(LISTED, &[]).await?;
        let listed: Listed = serde_json::from_value(answered.data).map_err(|_| {
            self.endpoint
                .refused_itself("LazyLibrarian's providers are not in the shape expected")
        })?;
        Ok(owned(listed.newznabs, Kind::Newznab)
            .chain(owned(listed.torznabs, Kind::Torznab))
            .collect())
    }

    async fn provider_said(&self, command: &str, fields: &[(&str, &str)]) -> Result<(), Failure> {
        let _: Envelope = self.read(command, fields).await?;
        Ok(())
    }

    /// The indexers the Prowlarr at `base` holds, read with `key`.
    async fn indexers(&self, base: &str, key: &str) -> Result<Vec<Indexer>, Failure> {
        let prowlarr = Endpoint::new(std::sync::Arc::clone(&self.http), base, PROWLARR);
        let request = Request {
            method: Method::Get,
            url: prowlarr.url(INDEXERS),
            headers: vec![(KEY_HEADER.to_owned(), key.to_owned())],
            body: None,
            pinned: None,
            deadline: None,
        };
        let response = prowlarr.send(&request).await?;
        prowlarr.decode(&response, "Prowlarr's indexers")
    }

    /// The providers LazyLibrarian should hold for the aggregator at `base`, read in
    /// `protocol` and called `aggregator`, with `key`.
    async fn providing(
        &self,
        (base, protocol, aggregator): (&str, &str, &str),
        key: &str,
        downloads: Downloads,
    ) -> Result<BTreeMap<(Kind, Source), Provider>, Failure> {
        let provider = |kind, name: String, host: String| Provider {
            kind,
            name,
            host,
            key: key.to_owned(),
        };
        if protocol == NZBHYDRA2 {
            return Ok(downloads
                .usenet
                .then(|| {
                    let host = format!("{base}{NEWZNAB_PATH}");
                    (
                        (Kind::Newznab, Source::Hydra),
                        provider(Kind::Newznab, named(aggregator, &Source::Hydra), host),
                    )
                })
                .into_iter()
                .collect());
        }
        let indexers = self.indexers(base, key).await?;
        Ok(indexers
            .into_iter()
            .filter(|indexer| indexer.enable)
            .filter_map(|indexer| {
                let kind = kind_for(&indexer.protocol, downloads)?;
                let source = Source::Indexer {
                    aggregator: aggregator.to_owned(),
                    id: indexer.id,
                };
                let host = format!("{base}/{}{NEWZNAB_PATH}", indexer.id);
                let name = named(&indexer.name, &source);
                Some(((kind, source), provider(kind, name, host)))
            })
            .collect())
    }

    /// LazyLibrarian's own providers for the aggregator at `base` made what `wanted` says:
    /// each added switched on, changed where its name, address or key moved, or deleted,
    /// one the operator switched off left off, and none of anybody else's touched.
    async fn hold(
        &self,
        base: &str,
        held: &[Own],
        mut wanted: BTreeMap<(Kind, Source), Provider>,
    ) -> Result<(), Failure> {
        for own in held.iter().filter(|own| own.base == base) {
            let is = &own.provider;
            match wanted.remove(&(is.kind, own.source.clone())) {
                Some(should) if should == *is => {}
                Some(should) => {
                    self.provider_said(
                        CHANGE,
                        &[
                            ("name", &is.name),
                            ("providertype", is.kind.provider_type()),
                            ("altername", &should.name),
                            ("HOST", &should.host),
                            ("prov_apikey", &should.key),
                        ],
                    )
                    .await?;
                }
                None => {
                    self.provider_said(
                        DELETE,
                        &[
                            ("name", &is.name),
                            ("providertype", is.kind.provider_type()),
                        ],
                    )
                    .await?;
                }
            }
        }
        for added in wanted.into_values() {
            self.provider_said(
                ADD,
                &[
                    ("type", added.kind.provider_type()),
                    ("name", &added.name),
                    ("HOST", &added.host),
                    ("prov_apikey", &added.key),
                    ("enabled", ON),
                ],
            )
            .await?;
        }
        Ok(())
    }

    /// The aggregator at `base` read again, in `protocol`, called `aggregator`, with `key`.
    async fn follow(
        &self,
        (base, protocol, aggregator): (&str, &str, &str),
        key: &str,
        held: &[Own],
    ) -> Result<(), Failure> {
        let downloads = self.downloads().await?;
        let wanted = self
            .providing((base, protocol, aggregator), key, downloads)
            .await?;
        self.hold(base, held, wanted).await
    }
}

#[async_trait]
impl PullsIndexers for LazyLibrarian {
    async fn aggregators(&self) -> Result<Vec<KnownAggregator>, Failure> {
        Ok(self
            .handed
            .all()
            .into_values()
            .map(|handed| KnownAggregator {
                id: handed.url.clone(),
                url: handed.url,
                keyed: !handed.key.is_empty(),
            })
            .collect())
    }

    async fn add_aggregator(&self, aggregator: &AggregatorAt) -> Result<(), Failure> {
        let protocol = aggregator.protocol.0.as_str();
        if ![SERVARR, NZBHYDRA2].contains(&protocol) {
            return Err(unsupported(READS));
        }
        let base = aggregator.url.trim_end_matches('/');
        let held = self.own_providers().await?;
        self.follow((base, protocol, &aggregator.name), &aggregator.key, &held)
            .await?;
        self.handed.hand(base, aggregator);
        Ok(())
    }

    async fn pull(&self) -> Result<(), Failure> {
        let handed = self.handed.all();
        if handed.is_empty() {
            return Ok(());
        }
        let held = self.own_providers().await?;
        for (base, aggregator) in &handed {
            self.follow(
                (base, &aggregator.protocol.0, &aggregator.name),
                &aggregator.key,
                &held,
            )
            .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

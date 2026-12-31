//! `library.curate` as LazyLibrarian answers it: who it is, whether it wants anything, the
//! books it holds and what became of each, a search for one, and how many search providers
//! it searches; and every operation its API has no equivalent for, answered unsupported.

use async_trait::async_trait;
use lemonfiber_ports::media::{Format, Kind, TitleKind};
use lemonfiber_ports::service::{
    AddPlan, Added, Carried, Carrying, Catalogue, CatalogueEntry, Clearing, ClientProbe,
    CuratedFile, CuratedTitle, CuratorId, CustomFormats, CutoffUnmet, DeletedFile, DownloadClient,
    Downloading, Failure, FoundItem, Fulfilling, Grabbed, Heard, Identity, Importing, ItemPart,
    Maintenance, Matched, MusicQuality, Pipeline, QualityProfile, QualityReleases, Queue,
    QueueItem, Queues, Record, Recounting, RegisteredClient, RegisteredFolder, ReleaseProbe,
    RootFolder, Scored, StuckItem, TitleRequest, TraceEvent,
};
use lemonfiber_ports::Client;
use serde_json::Value;

use super::wire::Held;
use super::{tracing, unsupported, LazyLibrarian};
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

pub(super) const NO_CLIENT_TEST: &str = "LazyLibrarian's API tests no download client";

pub(super) const NO_FOLDERS: &str = "LazyLibrarian's API registers and lists no root folder";

pub(super) const NO_PROFILES: &str = "LazyLibrarian holds no quality profiles";

pub(super) const NO_FORMATS: &str = "LazyLibrarian holds no custom formats";

pub(super) const NO_UPGRADES: &str = "LazyLibrarian holds no quality cutoff to upgrade a book to";

pub(super) const NO_HARDLINKS: &str =
    "LazyLibrarian's API says nothing of whether it imports by hard link";

pub(super) const NO_RECORDS: &str = "LazyLibrarian carries no records to or from another curator";

pub(super) const NO_MUSIC: &str = "LazyLibrarian files no music";

pub(super) const NO_QUEUE: &str = "LazyLibrarian's API answers no queue of the downloads it tracks";

pub(super) const NO_RELEASES: &str = "LazyLibrarian's API answers no release it would grab";

pub(super) const NOT_RECOUNTED: &str = "LazyLibrarian posts nothing it does to an address";

pub(super) const NO_SIZES: &str =
    "LazyLibrarian's API tells how far along a download is, never how many bytes are left of it";

pub(super) const NO_UNQUEUE: &str =
    "LazyLibrarian's API takes no download out of its download client";

pub(super) const NO_REGRAB: &str =
    "LazyLibrarian's API snatches no release it is handed, only one it picks itself";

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
        id: Some(held.book_id.as_str())
            .filter(|id| !id.is_empty())
            .map(CuratorId::from),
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

    async fn register_download_client(&self, client: &DownloadClient) -> Result<(), Failure> {
        self.register(client).await
    }

    async fn update_download_client(
        &self,
        id: &str,
        client: &DownloadClient,
    ) -> Result<(), Failure> {
        self.update(id, client).await
    }

    async fn set_client_field(
        &self,
        id: &str,
        field: &str,
        value: Option<&str>,
    ) -> Result<(), Failure> {
        self.set_field(id, field, value).await
    }

    async fn forget_download_client(&self, id: &str) -> Result<(), Failure> {
        self.forget(id).await
    }

    async fn test_download_clients(&self) -> Result<Vec<ClientProbe>, Failure> {
        Err(unsupported(NO_CLIENT_TEST))
    }

    async fn register_root_folder(&self, _folder: &RootFolder) -> Result<(), Failure> {
        Err(unsupported(NO_FOLDERS))
    }

    async fn root_folders(&self) -> Result<Vec<RegisteredFolder>, Failure> {
        Err(unsupported(NO_FOLDERS))
    }

    async fn download_clients(&self) -> Result<Vec<RegisteredClient>, Failure> {
        self.held_clients().await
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
    async fn library(&self, kind: TitleKind) -> Result<Vec<FoundItem>, Failure> {
        books_alone(kind)?;
        self.books().await
    }

    async fn find_items(&self, kind: TitleKind, term: &str) -> Result<Vec<FoundItem>, Failure> {
        let needle = term.to_lowercase();
        Ok(self
            .library(kind)
            .await?
            .into_iter()
            .filter(|book| book.title.to_lowercase().contains(&needle))
            .collect())
    }

    async fn item_history(
        &self,
        kind: TitleKind,
        id: &CuratorId,
    ) -> Result<Vec<TraceEvent>, Failure> {
        books_alone(kind)?;
        Ok(self
            .snatches_of(id)
            .await?
            .iter()
            .flat_map(tracing::events)
            .collect())
    }

    async fn item_queue(&self, kind: TitleKind, id: &CuratorId) -> Result<Vec<QueueItem>, Failure> {
        books_alone(kind)?;
        Ok(self
            .snatches_of(id)
            .await?
            .iter()
            .filter_map(tracing::queued)
            .collect())
    }

    async fn item_parts(
        &self,
        kind: TitleKind,
        _id: &CuratorId,
        _season: Option<u32>,
    ) -> Result<Vec<ItemPart>, Failure> {
        books_alone(kind)?;
        Ok(Vec::new())
    }

    async fn stuck_items(&self, kind: TitleKind) -> Result<Vec<StuckItem>, Failure> {
        books_alone(kind)?;
        self.stuck().await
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

    async fn held_title(
        &self,
        _kind: Kind,
        _id: &CuratorId,
    ) -> Result<Option<CuratedTitle>, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn request(&self, _kind: Kind, _request: &TitleRequest) -> Result<CuratedTitle, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn search(&self, kind: TitleKind, id: &CuratorId) -> Result<(), Failure> {
        books_alone(kind)?;
        self.searched(&[("id", id.as_str())]).await
    }

    async fn remove(&self, _kind: Kind, _id: &CuratorId) -> Result<(), Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn downloading(&self, _kind: TitleKind) -> Result<Vec<Downloading>, Failure> {
        Err(unsupported(NO_SIZES))
    }

    async fn unqueue(
        &self,
        _kind: TitleKind,
        _id: &CuratorId,
        _blocklist: bool,
    ) -> Result<String, Failure> {
        Err(unsupported(NO_UNQUEUE))
    }

    async fn grab(
        &self,
        _kind: TitleKind,
        _id: &CuratorId,
        _release: &str,
    ) -> Result<Grabbed, Failure> {
        Err(unsupported(NO_REGRAB))
    }
}

#[async_trait]
impl Clearing for LazyLibrarian {
    async fn files(&self, _kind: Kind, _id: &CuratorId) -> Result<Vec<CuratedFile>, Failure> {
        Err(unsupported(BOOKS_ALONE))
    }

    async fn delete_files(
        &self,
        _kind: Kind,
        _id: &CuratorId,
        _files: &[CuratorId],
    ) -> Result<Vec<DeletedFile>, Failure> {
        Err(unsupported(BOOKS_ALONE))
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

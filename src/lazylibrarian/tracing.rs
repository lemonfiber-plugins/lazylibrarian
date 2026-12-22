//! What LazyLibrarian tells of the books it holds, each named by its metadata source's id:
//! the books themselves, and each release its history holds it sent to a download client
//! for one.

use std::collections::BTreeSet;

use lemonfiber_ports::service::stage::{Outcome, Stage};
use lemonfiber_ports::service::{CuratorId, Failure, FoundItem, QueueItem, StuckItem, TraceEvent};

use super::wire::{Held, Snatch};
use super::LazyLibrarian;

const HISTORY: &str = "getHistory";

/// A release handed to the download client and not yet back from it.
const SNATCHED: &str = "Snatched";

/// A release downloaded whole that the download client still seeds.
const SEEDING: &str = "Seeding";

/// A release downloaded and filed into the library.
const PROCESSED: &str = "Processed";

/// A release whose download LazyLibrarian gave up on.
const FAILED: &str = "Failed";

/// A release the download client failed or lost, not yet given up on.
const ABORTED: &str = "Aborted";

/// Each status of a release that was sent to the download client, with where it ended,
/// where it has ended.
const SENT: [(&str, Option<Outcome>); 5] = [
    (SNATCHED, None),
    (SEEDING, None),
    (PROCESSED, Some(Outcome::Imported)),
    (FAILED, Some(Outcome::DownloadFailed)),
    (ABORTED, Some(Outcome::DownloadFailed)),
];

/// Each status of a release still with the download client, with the stage it is at and
/// whether it is stuck there.
const QUEUED: [(&str, Stage, bool); 3] = [
    (SNATCHED, Stage::Grabbed, false),
    (SEEDING, Stage::Downloaded, false),
    (ABORTED, Stage::Downloading, true),
];

impl LazyLibrarian {
    /// Every book LazyLibrarian holds, the ones asked for or filed first.
    pub(super) async fn books(&self) -> Result<Vec<FoundItem>, Failure> {
        let mut books: Vec<FoundItem> = self
            .shelf(&[])
            .await?
            .into_iter()
            .filter_map(found)
            .collect();
        books.sort_by_key(|book| !book.monitored);
        Ok(books)
    }

    /// Each release LazyLibrarian sent for the book `id`, newest first.
    pub(super) async fn snatches_of(&self, id: &CuratorId) -> Result<Vec<Snatch>, Failure> {
        Ok(self
            .history()
            .await?
            .into_iter()
            .filter(|snatch| snatch.book_id.as_deref() == Some(id.as_str()))
            .collect())
    }

    /// Every book whose release the download client failed and LazyLibrarian has not yet
    /// given up on, each once.
    pub(super) async fn stuck(&self) -> Result<Vec<StuckItem>, Failure> {
        let mut named = BTreeSet::new();
        let stuck: Vec<(String, Stage)> = self
            .history()
            .await?
            .iter()
            .filter_map(|snatch| {
                let book = snatch.book_id.clone()?;
                queued(snatch)
                    .filter(|queued| queued.stuck)
                    .map(|queued| (book, queued.stage))
            })
            .filter(|(book, _)| named.insert(book.clone()))
            .collect();
        if stuck.is_empty() {
            return Ok(Vec::new());
        }
        let books = self.shelf(&[]).await?;
        Ok(stuck
            .into_iter()
            .filter_map(|(book, stage)| {
                let held = books.iter().find(|held| held.book_id == book)?;
                Some(StuckItem {
                    title: held.book_name.clone(),
                    stage,
                    queued: None,
                    title_id: Some(CuratorId::from(book)),
                    release: None,
                })
            })
            .collect())
    }

    /// Every release LazyLibrarian sent to a download client, newest first.
    async fn history(&self) -> Result<Vec<Snatch>, Failure> {
        let mut history: Vec<Snatch> = self.read(HISTORY, &[]).await?;
        history.reverse();
        Ok(history)
    }
}

/// `held` as a book a trace can follow, where LazyLibrarian names it by an id.
fn found(held: Held) -> Option<FoundItem> {
    if held.book_id.is_empty() {
        return None;
    }
    Some(FoundItem {
        monitored: held.asked() || held.here(),
        has_file: Some(held.files() > 0),
        year: held.year(),
        title: held.book_name,
        id: CuratorId::from(held.book_id),
        reference: None,
    })
}

/// What `snatch` tells of its book's journey, newest first: where it ended, where it has,
/// after the release was sent to the download client.
pub(super) fn events(snatch: &Snatch) -> Vec<TraceEvent> {
    SENT.iter()
        .find(|(status, _)| snatch.status.as_deref() == Some(*status))
        .map(|(_, ended)| {
            ended
                .iter()
                .copied()
                .chain(std::iter::once(Outcome::Grabbed))
                .map(|outcome| TraceEvent {
                    outcome,
                    at: None,
                    part: None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Where `snatch` stands with the download client, where it is still there.
pub(super) fn queued(snatch: &Snatch) -> Option<QueueItem> {
    QUEUED
        .iter()
        .find(|(status, _, _)| snatch.status.as_deref() == Some(*status))
        .map(|(_, stage, stuck)| QueueItem {
            part: None,
            stage: *stage,
            stuck: *stuck,
        })
}

#[cfg(test)]
mod tests;

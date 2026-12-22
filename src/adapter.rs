//! What this adapter says it is, and the kit that serves its contracts.

use std::sync::Arc;

use lemonfiber_adapter_kit::{Kit, Readiness};
use lemonfiber_contract::adapter::{About, Release};
use lemonfiber_contract::capabilities::{books, indexer, library};

use crate::lazylibrarian::LazyLibrarian;

/// Where LazyLibrarian answers, by its service id and the port it listens on.
pub const ADDRESS: &str = "http://lazylibrarian:5299";

/// The part of `upstream.json` holding the key LazyLibrarian answers its API to.
pub const API_KEY: &str = "api_key";

/// The upstream this adapter fronts, as its project names itself.
pub const UPSTREAM: &str = "LazyLibrarian";

/// The minor of `books.curate` it answers up to: the one a candidate says it is
/// approximate from, which every author and series it derives is.
pub const BOOKS_MINOR: u32 = 2;

include!(concat!(env!("OUT_DIR"), "/fronted.rs"));

/// What this adapter says it is: the contracts it speaks and the release it supports.
#[must_use]
pub fn about() -> About {
    About {
        speaks: vec![
            lemonfiber_contract::spoken(indexer::pull::CAPABILITY, indexer::pull::MAJOR),
            lemonfiber_contract::spoken_at(
                library::curate::CAPABILITY,
                library::curate::MAJOR,
                lemonfiber_ports::service::TEXT_IDS,
            ),
            lemonfiber_contract::spoken_at(
                books::curate::CAPABILITY,
                books::curate::MAJOR,
                BOOKS_MINOR,
            ),
        ],
        upstream: UPSTREAM.to_owned(),
        releases: vec![Release {
            version: RELEASE.to_owned(),
            digest: DIGEST.to_owned(),
        }],
    }
}

/// The contracts, served from `lazylibrarian` under `key`, ready while LazyLibrarian
/// answers its API.
#[must_use]
pub fn kit(key: String, lazylibrarian: Arc<LazyLibrarian>) -> Kit {
    let asked = Arc::clone(&lazylibrarian);
    let ready: Readiness = Arc::new(move || {
        let asked = Arc::clone(&asked);
        Box::pin(async move { asked.answers().await })
    });
    Kit::new(key, about())
        .ready_when(ready)
        .serving(indexer::pull::served(Arc::clone(&lazylibrarian)))
        .serving(library::curate::served(Arc::clone(&lazylibrarian)))
        .serving(books::curate::served(lazylibrarian))
}

#[cfg(test)]
mod tests;

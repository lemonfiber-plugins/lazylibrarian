//! What every test of the client builds on: a LazyLibrarian answering by command, the key
//! it is asked with, and what it was sent.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::service::Failure;

use super::LazyLibrarian;

pub const BASE: &str = "http://lazylibrarian:5299";

pub const KEY: &str = "0123456789abcdef0123456789abcdef";

pub const KEY_REFUSED: &str =
    r#"{"Success": false, "Data": "", "Error": {"Code": 401, "Message": "Incorrect API key"}}"#;

pub const VERSION: &str =
    r#"{"Success": true, "Data": "a0144759", "Error": {"Code": 200, "Message": "OK"}}"#;

/// A LazyLibrarian at [`BASE`] asked over `http` with [`KEY`].
pub fn lazylibrarian_in(http: &Arc<Fake>) -> LazyLibrarian {
    LazyLibrarian::new(http.clone(), BASE, Arc::new(KEY.to_owned()))
}

/// A LazyLibrarian answering each command a route's fragment names, and the transport.
pub fn answering(routes: Vec<(&'static str, Answer)>) -> (LazyLibrarian, Arc<Fake>) {
    let http = Fake::by_path(routes);
    (lazylibrarian_in(&http), http)
}

/// Each command `http` was sent, as its query beneath [`BASE`].
pub fn sent(http: &Fake) -> Vec<String> {
    http.requests()
        .into_iter()
        .map(|one| one.url.trim_start_matches(BASE).to_owned())
        .collect()
}

/// A reply of `body` with the status LazyLibrarian answers everything with.
pub fn said(body: &str) -> Answer {
    Answer::reply(200, body.to_owned())
}

/// What LazyLibrarian was refused for, where `answer` is a refusal.
pub fn refusal<T>(answer: Result<T, Failure>) -> Option<String> {
    match answer {
        Err(Failure::Refused { detail, .. }) => Some(detail),
        _ => None,
    }
}

/// Why LazyLibrarian cannot do it, where `answer` says it cannot.
pub fn unsupported_for<T>(answer: Result<T, Failure>) -> Option<String> {
    match answer {
        Err(Failure::Unsupported { detail, .. }) => Some(detail),
        _ => None,
    }
}

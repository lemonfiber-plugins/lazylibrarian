//! What LazyLibrarian's API answers about books: a book its metadata source found, a book
//! its own database holds, with where each stands in its two libraries, and a release it
//! sent to a download client for one.

use lemonfiber_ports::service::CandidateState;
use serde::Deserialize;
use serde_json::Value;

const PUBLISHED: [&str; 2] = ["https://", "http://"];

const HERE: [&str; 2] = ["Open", "Have"];

const ASKED: [&str; 3] = ["Wanted", "Snatched", "Seeding"];

const YEAR_DIGITS: usize = 4;

const EBOOK: &str = "ebook";

const AUDIOBOOK: &str = "audiobook";

const BOTH: &str = "both";

#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct Found {
    #[serde(default)]
    pub(super) bookid: String,
    #[serde(default)]
    pub(super) bookname: String,
    #[serde(default)]
    pub(super) authorid: Option<String>,
    #[serde(default)]
    pub(super) authorname: Option<String>,
    #[serde(default)]
    bookpub: Value,
    #[serde(default)]
    bookimg: Option<String>,
    #[serde(default)]
    pub(super) series: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Held {
    #[serde(rename = "BookID", default)]
    pub(super) book_id: String,
    #[serde(default)]
    pub(super) book_name: String,
    #[serde(default)]
    pub(super) author_name: Option<String>,
    #[serde(default)]
    book_date: Option<String>,
    #[serde(default)]
    pub(super) status: Option<String>,
    #[serde(default)]
    pub(super) audio_status: Option<String>,
    #[serde(default)]
    book_library: Option<String>,
    #[serde(default)]
    audio_library: Option<String>,
}

/// One release LazyLibrarian sent, or was about to send, to a download client, as its
/// history holds it: the book it is of and where it stands.
#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct Snatch {
    #[serde(rename = "BookID", default)]
    pub(super) book_id: Option<String>,
    #[serde(rename = "Status", default)]
    pub(super) status: Option<String>,
}

impl Found {
    pub(super) fn year(&self) -> Option<u16> {
        match &self.bookpub {
            Value::Number(number) => number.as_u64().and_then(|year| u16::try_from(year).ok()),
            Value::String(text) => year_in(text),
            _ => None,
        }
    }

    pub(super) fn cover(&self) -> Option<String> {
        self.bookimg
            .as_deref()
            .filter(|image| PUBLISHED.iter().any(|scheme| image.starts_with(scheme)))
            .map(str::to_owned)
    }

    pub(super) fn by(&self) -> Option<&str> {
        self.authorname.as_deref().filter(|name| !name.is_empty())
    }

    pub(super) fn series_name(&self) -> Option<&str> {
        match &self.series {
            Some(Value::String(name)) if !name.trim().is_empty() => Some(name.trim()),
            _ => None,
        }
    }
}

impl Held {
    pub(super) fn year(&self) -> Option<u16> {
        self.book_date.as_deref().and_then(year_in)
    }

    pub(super) fn by(&self) -> Option<&str> {
        self.author_name.as_deref().filter(|name| !name.is_empty())
    }

    fn statuses(&self) -> [&str; 2] {
        [
            self.status.as_deref().unwrap_or_default(),
            self.audio_status.as_deref().unwrap_or_default(),
        ]
    }

    pub(super) fn here(&self) -> bool {
        self.statuses().iter().any(|status| HERE.contains(status))
    }

    pub(super) fn asked(&self) -> bool {
        self.statuses().iter().any(|status| ASKED.contains(status))
    }

    pub(super) fn state(&self) -> CandidateState {
        if self.here() {
            CandidateState::Here
        } else if self.asked() {
            CandidateState::Asked
        } else {
            CandidateState::MayAsk
        }
    }

    pub(super) fn format(&self, household: &'static str) -> &'static str {
        match self.statuses().map(kept) {
            [true, true] => BOTH,
            [true, false] => EBOOK,
            [false, true] => AUDIOBOOK,
            [false, false] => household,
        }
    }

    pub(super) fn files(&self) -> u32 {
        let held = [&self.book_library, &self.audio_library]
            .into_iter()
            .filter(|library| library.as_deref().is_some_and(|added| !added.is_empty()))
            .count();
        u32::try_from(held).unwrap_or(u32::MAX)
    }
}

pub(super) fn of_many<'a>(books: impl Iterator<Item = &'a Held>) -> CandidateState {
    let books: Vec<&Held> = books.collect();
    let here = books.iter().filter(|one| one.here()).count();
    if here > 0 && here == books.len() {
        CandidateState::Here
    } else if here > 0 {
        CandidateState::PartlyHere
    } else if books.iter().any(|one| one.asked()) {
        CandidateState::Asked
    } else {
        CandidateState::MayAsk
    }
}

pub(super) const fn household(ebooks: bool, audiobooks: bool) -> &'static str {
    match (ebooks, audiobooks) {
        (true, true) => BOTH,
        (false, true) => AUDIOBOOK,
        _ => EBOOK,
    }
}

fn kept(status: &str) -> bool {
    HERE.contains(&status) || ASKED.contains(&status)
}

fn year_in(text: &str) -> Option<u16> {
    let digits = text.get(..YEAR_DIGITS)?;
    if digits.chars().all(|digit| digit.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests;

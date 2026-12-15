//! What LazyLibrarian's API answers about books: a book its metadata source found, and a
//! book its own database holds, with where each stands in its two libraries.

use lemonfiber_ports::service::CandidateState;
use serde::Deserialize;
use serde_json::Value;

const PUBLISHED: [&str; 2] = ["https://", "http://"];

const HERE: [&str; 2] = ["Open", "Have"];

const ASKED: [&str; 3] = ["Wanted", "Snatched", "Seeding"];

const YEAR_DIGITS: usize = 4;

/// One book LazyLibrarian's metadata source found for words: `findBook`'s answer.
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

/// One book LazyLibrarian's database holds: `getAllBooks`' answer.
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

    pub(super) fn files(&self) -> u32 {
        let held = [&self.book_library, &self.audio_library]
            .into_iter()
            .filter(|library| library.as_deref().is_some_and(|added| !added.is_empty()))
            .count();
        u32::try_from(held).unwrap_or(u32::MAX)
    }
}

/// Where books of many stand together: all here, some here, asked for, or none of these.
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

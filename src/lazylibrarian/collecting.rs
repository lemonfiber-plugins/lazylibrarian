//! `books.curate` as LazyLibrarian answers it: books found by words a page at a time, and
//! the authors and series of those books; one by the reference this adapter composes for
//! it; a book asked for in the library a profile names; and its two libraries as the
//! profiles and root folders a request is made with.

use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_contract::capabilities::books;
use lemonfiber_ports::service::{
    AskedWith, BookAsk, BookCurating, BookUnit, Candidate, CandidateState, Candidates, CuratedUnit,
    Failure, Profile,
};

use super::wire::{household, of_many, Found, Held};
use super::{unsupported, LazyLibrarian, DONE};
use reference::Reference;

mod reference;

const FIND: &str = "findBook";

const ADD: &str = "addBook";

const QUEUE: &str = "queueBook";

const SEARCH: &str = "searchBook";

const SETTINGS_GROUP: &str = "General";

const PAGE: usize = 20;

const FINDING_WITHIN: Duration = Duration::from_secs(25);

const NAMED_ALONE: &str = "-";

const ADDED: &str = "true";

const NO_SEARCH_METHOD: &str = "No search methods set, check config";

const ANSWERED_BEFORE: Duration = Duration::from_secs(20);

const ADDING_WITHIN: Duration = books::REQUEST_DEADLINE.saturating_sub(ANSWERED_BEFORE);

const NO_SUCH_PAGE: &str = "that page begins nowhere a lookup gives";

const NOT_IN_THE_CATALOGUE: &str = "its catalogue holds no such reference";

const NO_SUCH_PROFILE: &str = "it holds no such quality profile";

const NO_SERIES: &str =
    "the metadata source LazyLibrarian finds books with names no series of any book it finds";

const FOLLOWS_NO_AUTHOR: &str = "LazyLibrarian gives an author's later books the status it gives \
     every new book, so it cannot want one author's later books alone";

const FOLLOWS_NO_SERIES: &str = "LazyLibrarian adds a series by the id its own database gives \
     it, which no book its metadata source finds carries";

pub(super) const REMOVES_NOTHING: &str = "LazyLibrarian's API deletes no book and no file of one";

const EBOOKS_SHOWN: &str = "EBOOK_TAB";

const AUDIOBOOKS_SHOWN: &str = "AUDIO_TAB";

const SWITCHED_ON: [&str; 2] = ["1", "True"];

struct House {
    books: Vec<Held>,
    format: &'static str,
}

impl House {
    fn holding(&self, id: &str) -> Option<&Held> {
        self.books.iter().find(|one| one.book_id == id)
    }
}

struct Library {
    profile: i64,
    named: &'static str,
    setting: &'static str,
}

const LIBRARIES: [Library; 2] = [
    Library {
        profile: 1,
        named: "eBook",
        setting: "EBOOK_DIR",
    },
    Library {
        profile: 2,
        named: "AudioBook",
        setting: "AUDIO_DIR",
    },
];

impl LazyLibrarian {
    fn not_in_the_catalogue(&self) -> Failure {
        self.endpoint.refused_itself(NOT_IN_THE_CATALOGUE)
    }

    async fn found(&self, term: &str) -> Result<Vec<Found>, Failure> {
        let response = self
            .answered(FIND, &[("name", term)], Some(FINDING_WITHIN))
            .await?;
        self.endpoint
            .decode(&response, "LazyLibrarian's answer to findBook")
    }

    async fn setting(&self, name: &str) -> Result<String, Failure> {
        Ok(self
            .configured(SETTINGS_GROUP, name)
            .await?
            .unwrap_or_default())
    }

    async fn switched_on(&self, name: &str) -> Result<bool, Failure> {
        Ok(SWITCHED_ON.contains(&self.setting(name).await?.as_str()))
    }

    async fn house(&self) -> Result<House, Failure> {
        Ok(House {
            books: self.shelf(&[]).await?,
            format: household(
                self.switched_on(EBOOKS_SHOWN).await?,
                self.switched_on(AUDIOBOOKS_SHOWN).await?,
            ),
        })
    }

    async fn book_candidate(
        &self,
        reference: &Reference,
        asked: &str,
    ) -> Result<Option<Candidate>, Failure> {
        let house = self.house().await?;
        if let Some(held) = house.holding(&reference.id) {
            return Ok(Some(held_book(asked.to_owned(), held, house.format)));
        }
        Ok(self
            .found_again(reference)
            .await?
            .map(|one| found_book(asked.to_owned(), &one, &house)))
    }

    async fn found_again(&self, reference: &Reference) -> Result<Option<Found>, Failure> {
        let title = format!("\"{}\"", reference.word(0).replace('"', " "));
        let with_author = format!("{} {}", reference.word(0), reference.word(1));
        let (by_title, with_author) =
            tokio::join!(self.found(&title), self.found(with_author.trim()));
        let mut unread = None;
        for found in [by_title, with_author] {
            match found {
                Ok(found) => {
                    let one = found.into_iter().find(|one| one.bookid == reference.id);
                    if one.is_some() {
                        return Ok(one);
                    }
                }
                Err(why) => unread = Some(why),
            }
        }
        unread.map_or(Ok(None), Err)
    }

    async fn author_candidate(
        &self,
        reference: &Reference,
        asked: &str,
    ) -> Result<Option<Candidate>, Failure> {
        let found = self.found(reference.word(0)).await?;
        let Some(one) = found.iter().find(|one| by_author(one, reference)) else {
            return Ok(None);
        };
        let house = self.house().await?;
        Ok(Some(author(asked.to_owned(), one, &house)))
    }

    async fn series_candidate(
        &self,
        reference: &Reference,
        asked: &str,
    ) -> Result<Option<Candidate>, Failure> {
        let found = self.found(reference.word(0)).await?;
        if names_no_series(&found) {
            return Err(unsupported(NO_SERIES));
        }
        let members = members(&found, reference.word(0));
        if members.is_empty() {
            return Ok(None);
        }
        let house = self.house().await?;
        Ok(Some(series(asked.to_owned(), &members, &house)))
    }

    async fn wanted(&self, ask: &BookAsk) -> Result<(), Failure> {
        let library = LIBRARIES
            .iter()
            .find(|one| one.profile == ask.quality_profile)
            .ok_or_else(|| self.endpoint.refused_itself(NO_SUCH_PROFILE))?;
        let folder = self.setting(library.setting).await?;
        if folder.is_empty() || folder != ask.root_folder {
            return Err(self.endpoint.refused_in_parts(&[
                "LazyLibrarian files its ",
                library.named,
                " library under its own folder, not the one asked",
            ]));
        }
        let reference = Reference::read(&ask.reference, words(BookUnit::Book))
            .ok_or_else(|| self.not_in_the_catalogue())?;
        let held = self
            .shelf(&[])
            .await?
            .iter()
            .any(|one| one.book_id == reference.id);
        if !held {
            let added = self
                .text(
                    ADD,
                    &[("id", reference.id.as_str()), ("wait", "1")],
                    Some(ADDING_WITHIN),
                )
                .await?;
            if added != ADDED {
                return Err(self.not_in_the_catalogue());
            }
        }
        let asked = [("id", reference.id.as_str()), ("type", library.named)];
        self.done(QUEUE, &asked).await?;
        if ask.search {
            self.searched(&asked).await?;
        }
        Ok(())
    }

    /// Ask LazyLibrarian to search for the book `asked` names, which it does wherever it
    /// holds a way to search.
    pub(super) async fn searched(&self, asked: &[(&str, &str)]) -> Result<(), Failure> {
        let said = self.text(SEARCH, asked, None).await?;
        if said == DONE || said == NO_SEARCH_METHOD {
            Ok(())
        } else {
            Err(self.not_done(&said))
        }
    }
}

#[async_trait]
impl BookCurating for LazyLibrarian {
    async fn lookup(
        &self,
        unit: BookUnit,
        term: &str,
        after: Option<&str>,
    ) -> Result<Candidates, Failure> {
        let from = after.map_or(Ok(0), |after| {
            after
                .parse::<usize>()
                .map_err(|_| self.endpoint.refused_itself(NO_SUCH_PAGE))
        })?;
        let found = self.found(term).await?;
        if unit == BookUnit::Series && names_no_series(&found) {
            return Err(unsupported(NO_SERIES));
        }
        let house = self.house().await?;
        let every: Vec<Candidate> = match unit {
            BookUnit::Book => found
                .iter()
                .map(|one| {
                    let reference = Reference::composed(
                        &one.bookid,
                        &[&one.bookname, one.by().unwrap_or_default()],
                    );
                    found_book(reference, one, &house)
                })
                .collect(),
            BookUnit::Author => authors(&found)
                .into_iter()
                .map(|one| {
                    author(
                        Reference::composed(author_id(one), &[one.by().unwrap_or_default()]),
                        one,
                        &house,
                    )
                })
                .collect(),
            BookUnit::Series => series_named(&found)
                .into_iter()
                .map(|name| {
                    series(
                        Reference::composed(NAMED_ALONE, &[name]),
                        &members(&found, name),
                        &house,
                    )
                })
                .collect(),
        };
        Ok(paged(every, from))
    }

    async fn candidate(
        &self,
        unit: BookUnit,
        reference: &str,
    ) -> Result<Option<Candidate>, Failure> {
        let Some(read) = Reference::read(reference, words(unit)) else {
            return Ok(None);
        };
        match unit {
            BookUnit::Book => self.book_candidate(&read, reference).await,
            BookUnit::Author => self.author_candidate(&read, reference).await,
            BookUnit::Series => self.series_candidate(&read, reference).await,
        }
    }

    async fn request(&self, ask: &BookAsk) -> Result<Candidate, Failure> {
        match ask.unit {
            BookUnit::Book => {}
            BookUnit::Author => return Err(unsupported(FOLLOWS_NO_AUTHOR)),
            BookUnit::Series => return Err(unsupported(FOLLOWS_NO_SERIES)),
        }
        self.wanted(ask).await?;
        self.candidate(BookUnit::Book, &ask.reference)
            .await?
            .ok_or_else(|| self.not_in_the_catalogue())
    }

    async fn profiles(&self) -> Result<AskedWith, Failure> {
        let mut with = AskedWith {
            units: vec![CuratedUnit::from(BookUnit::Book)],
            ..AskedWith::default()
        };
        for library in &LIBRARIES {
            let folder = self.setting(library.setting).await?;
            if folder.is_empty() {
                continue;
            }
            with.root_folders.push(folder);
            with.quality.push(Profile {
                id: library.profile,
                name: library.named.to_owned(),
            });
        }
        Ok(with)
    }

    async fn remove(&self, _unit: BookUnit, _reference: &str) -> Result<(), Failure> {
        Err(unsupported(REMOVES_NOTHING))
    }

    /// None: LazyLibrarian deletes no file of what is taken back, held or not.
    async fn files(&self, _unit: BookUnit, _reference: &str) -> Result<Vec<String>, Failure> {
        Ok(Vec::new())
    }
}

const fn words(unit: BookUnit) -> usize {
    match unit {
        BookUnit::Book => 2,
        BookUnit::Author | BookUnit::Series => 1,
    }
}

fn author_id(found: &Found) -> &str {
    found
        .authorid
        .as_deref()
        .filter(|id| !id.is_empty())
        .unwrap_or(NAMED_ALONE)
}

fn by_author(found: &Found, reference: &Reference) -> bool {
    if reference.id == NAMED_ALONE {
        found.by() == Some(reference.word(0))
    } else {
        author_id(found) == reference.id
    }
}

fn authors(found: &[Found]) -> Vec<&Found> {
    let mut kept: Vec<&Found> = Vec::new();
    for one in found.iter().filter(|one| one.by().is_some()) {
        let seen = kept.iter().any(|held| {
            if author_id(one) == NAMED_ALONE {
                author_id(held) == NAMED_ALONE && held.by() == one.by()
            } else {
                author_id(held) == author_id(one)
            }
        });
        if !seen {
            kept.push(one);
        }
    }
    kept
}

fn names_no_series(found: &[Found]) -> bool {
    !found.is_empty() && found.iter().all(|one| one.series.is_none())
}

fn series_named(found: &[Found]) -> Vec<&str> {
    let mut named: Vec<&str> = Vec::new();
    for name in found.iter().filter_map(Found::series_name) {
        if !named.contains(&name) {
            named.push(name);
        }
    }
    named
}

fn members<'a>(found: &'a [Found], name: &str) -> Vec<&'a Found> {
    found
        .iter()
        .filter(|one| one.series_name() == Some(name))
        .collect()
}

fn paged(every: Vec<Candidate>, from: usize) -> Candidates {
    let to = from.saturating_add(PAGE);
    let next = (every.len() > to).then(|| to.to_string());
    Candidates {
        found: every.into_iter().skip(from).take(PAGE).collect(),
        next,
    }
}

fn held_book(reference: String, held: &Held, household: &'static str) -> Candidate {
    Candidate {
        reference,
        name: held.book_name.clone(),
        by: held.by().map(str::to_owned),
        year: held.year(),
        cover: None,
        format: Some(held.format(household).to_owned()),
        state: held.state(),
        approximate: false,
    }
}

fn found_book(reference: String, found: &Found, house: &House) -> Candidate {
    let held = house.holding(&found.bookid);
    Candidate {
        reference,
        name: found.bookname.clone(),
        by: found.by().map(str::to_owned),
        year: found.year(),
        cover: found.cover(),
        format: Some(
            held.map_or(house.format, |one| one.format(house.format))
                .to_owned(),
        ),
        state: held.map_or(CandidateState::MayAsk, Held::state),
        approximate: false,
    }
}

fn author(reference: String, found: &Found, house: &House) -> Candidate {
    let name = found.by().unwrap_or_default();
    Candidate {
        reference,
        name: name.to_owned(),
        by: None,
        year: None,
        cover: None,
        format: Some(house.format.to_owned()),
        state: of_many(house.books.iter().filter(|one| one.by() == Some(name))),
        approximate: true,
    }
}

fn series(reference: String, members: &[&Found], house: &House) -> Candidate {
    let first = members.first();
    Candidate {
        reference,
        name: first
            .and_then(|one| one.series_name())
            .unwrap_or_default()
            .to_owned(),
        by: first.and_then(|one| one.by()).map(str::to_owned),
        year: None,
        cover: None,
        format: Some(house.format.to_owned()),
        state: of_many(
            house
                .books
                .iter()
                .filter(|one| members.iter().any(|member| member.bookid == one.book_id)),
        ),
        approximate: true,
    }
}

#[cfg(test)]
mod tests;

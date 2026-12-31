use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::service::{
    AskedWith, BookAsk, BookCurating as _, BookUnit, Candidate, CandidateState, CuratedUnit,
    Profile,
};
use serde_json::json;

use super::super::testing::{answering, refusal, said, sent, unsupported_for, KEY};
use super::reference::Reference;
use super::{
    FINDING_WITHIN, FOLLOWS_NO_AUTHOR, FOLLOWS_NO_SERIES, NOT_IN_THE_CATALOGUE, NO_SERIES,
    NO_SUCH_PAGE, NO_SUCH_PROFILE, PAGE, REMOVES_NOTHING,
};

const COVER: &str = "http://covers.openlibrary.org/b/id/1-M.jpg";

const BOOKS: &str = "/data/media/books";

const AUDIOBOOKS: &str = "/data/media/audiobooks";

const BOTH: &str = "both";

fn found() -> String {
    json!([
        {"bookid": "OL1W", "bookname": "Dune", "authorid": "OL79A",
         "authorname": "Frank Herbert", "bookpub": 1965, "bookimg": COVER},
        {"bookid": "OL2W", "bookname": "Children of Dune", "authorid": "OL79A",
         "authorname": "Frank Herbert", "bookpub": null, "bookimg": "images/nocover.png"},
        {"bookid": "OL3W", "bookname": "Dune Notes", "authorid": "",
         "authorname": "Anon Writer", "bookpub": "1999"},
        {"bookid": "OL4W", "bookname": "Dune Notes II", "authorname": "Anon Writer"},
        {"bookid": "OL5W", "bookname": "Untitled"}
    ])
    .to_string()
}

fn in_series() -> String {
    json!([
        {"bookid": "BN1", "bookname": "Dune", "authorname": "Frank Herbert", "series": "Dune"},
        {"bookid": "BN2", "bookname": "Dune Messiah", "authorname": "Frank Herbert",
         "series": "Dune"},
        {"bookid": "BN3", "bookname": "Emma", "authorname": "Jane Austen", "series": ""}
    ])
    .to_string()
}

fn shelf() -> String {
    json!([
        {"BookID": "OL1W", "BookName": "Dune", "AuthorName": "Frank Herbert",
         "BookDate": "1965-08-01", "Status": "Open", "AudioStatus": "Skipped"},
        {"BookID": "BN2", "BookName": "Dune Messiah", "AuthorName": "Frank Herbert",
         "Status": "Wanted"}
    ])
    .to_string()
}

fn lazylibrarian(finding: &str) -> (super::LazyLibrarian, Arc<Fake>) {
    answering(vec![
        ("cmd=findBook", said(finding)),
        ("cmd=getAllBooks", said(&shelf())),
        ("name=EBOOK_TAB", said("[1]")),
        ("name=AUDIO_TAB", said("[1]")),
        ("name=EBOOK_DIR", said(&format!("[{BOOKS}]"))),
        ("name=AUDIO_DIR", said(&format!("[{AUDIOBOOKS}]"))),
        ("cmd=addBook", said("true")),
        ("cmd=queueBook", said("OK")),
        ("cmd=searchBook", said("OK")),
    ])
}

fn book(id: &str, name: &str, by: &str) -> String {
    Reference::composed(id, &[name, by])
}

fn candidate(reference: String, name: &str, by: Option<&str>, state: CandidateState) -> Candidate {
    Candidate {
        reference,
        name: name.to_owned(),
        by: by.map(str::to_owned),
        year: None,
        cover: None,
        format: Some(BOTH.to_owned()),
        state,
        approximate: false,
    }
}

fn derived(reference: String, name: &str, by: Option<&str>, state: CandidateState) -> Candidate {
    Candidate {
        approximate: true,
        ..candidate(reference, name, by, state)
    }
}

fn ask(unit: BookUnit, reference: String, profile: i64, folder: &str, search: bool) -> BookAsk {
    BookAsk {
        unit,
        reference,
        root_folder: folder.to_owned(),
        quality_profile: profile,
        search,
    }
}

#[tokio::test]
async fn books_are_found_by_words_with_where_each_stands() {
    let (lazylibrarian, http) = lazylibrarian(&found());
    let page = lazylibrarian
        .lookup(BookUnit::Book, "dune herbert", None)
        .await
        .ok();
    let dune = Candidate {
        year: Some(1965),
        cover: Some(COVER.to_owned()),
        format: Some("ebook".to_owned()),
        ..candidate(
            book("OL1W", "Dune", "Frank Herbert"),
            "Dune",
            Some("Frank Herbert"),
            CandidateState::Here,
        )
    };
    let notes = Candidate {
        year: Some(1999),
        ..candidate(
            book("OL3W", "Dune Notes", "Anon Writer"),
            "Dune Notes",
            Some("Anon Writer"),
            CandidateState::MayAsk,
        )
    };
    assert_eq!(
        page.map(|page| (page.found, page.next)),
        Some((
            vec![
                dune,
                candidate(
                    book("OL2W", "Children of Dune", "Frank Herbert"),
                    "Children of Dune",
                    Some("Frank Herbert"),
                    CandidateState::MayAsk
                ),
                notes,
                candidate(
                    book("OL4W", "Dune Notes II", "Anon Writer"),
                    "Dune Notes II",
                    Some("Anon Writer"),
                    CandidateState::MayAsk
                ),
                candidate(
                    book("OL5W", "Untitled", ""),
                    "Untitled",
                    None,
                    CandidateState::MayAsk
                ),
            ],
            None
        ))
    );
    assert_eq!(
        sent(&http),
        [
            format!("/api?cmd=findBook&name=dune+herbert&apikey={KEY}"),
            format!("/api?cmd=getAllBooks&apikey={KEY}"),
            format!("/api?cmd=readCFG&name=EBOOK_TAB&group=General&apikey={KEY}"),
            format!("/api?cmd=readCFG&name=AUDIO_TAB&group=General&apikey={KEY}"),
        ]
    );
}

#[tokio::test]
async fn a_lookup_is_answered_a_page_at_a_time() {
    let many: Vec<serde_json::Value> = (0..PAGE + 5)
        .map(|at| json!({"bookid": format!("OL{at}W"), "bookname": format!("Book {at}")}))
        .collect();
    let (lazylibrarian, http) = lazylibrarian(&json!(many).to_string());
    let first = lazylibrarian
        .lookup(BookUnit::Book, "book", None)
        .await
        .ok();
    assert_eq!(
        first.map(|page| (page.found.len(), page.next)),
        Some((PAGE, Some(PAGE.to_string())))
    );
    let rest = lazylibrarian
        .lookup(BookUnit::Book, "book", Some(&PAGE.to_string()))
        .await
        .ok();
    assert_eq!(
        rest.map(|page| (page.found.first().map(|one| one.name.clone()), page.next)),
        Some((Some(format!("Book {PAGE}")), None))
    );
    let asked = http.requests().len();
    assert_eq!(
        refusal(
            lazylibrarian
                .lookup(BookUnit::Book, "book", Some("ten"))
                .await
        )
        .as_deref(),
        Some(NO_SUCH_PAGE)
    );
    assert_eq!(http.requests().len(), asked);
}

#[tokio::test]
async fn authors_are_derived_from_the_books_found_one_to_an_id_or_else_to_a_name() {
    let (lazylibrarian, _) = lazylibrarian(&found());
    let page = lazylibrarian
        .lookup(BookUnit::Author, "dune", None)
        .await
        .ok();
    assert_eq!(
        page.map(|page| page.found),
        Some(vec![
            derived(
                Reference::composed("OL79A", &["Frank Herbert"]),
                "Frank Herbert",
                None,
                CandidateState::PartlyHere
            ),
            derived(
                Reference::composed("-", &["Anon Writer"]),
                "Anon Writer",
                None,
                CandidateState::MayAsk
            ),
        ])
    );
}

#[tokio::test]
async fn series_are_derived_only_where_the_books_found_name_them() {
    let (unnamed, _) = lazylibrarian(&found());
    assert_eq!(
        unsupported_for(unnamed.lookup(BookUnit::Series, "dune", None).await).as_deref(),
        Some(NO_SERIES)
    );
    let (nothing, _) = lazylibrarian("[]");
    assert_eq!(
        nothing
            .lookup(BookUnit::Series, "dune", None)
            .await
            .ok()
            .map(|page| page.found),
        Some(Vec::new())
    );
    let (named, _) = lazylibrarian(&in_series());
    let page = named.lookup(BookUnit::Series, "dune", None).await.ok();
    assert_eq!(
        page.map(|page| page.found),
        Some(vec![derived(
            Reference::composed("-", &["Dune"]),
            "Dune",
            Some("Frank Herbert"),
            CandidateState::Asked
        )])
    );
}

#[tokio::test]
async fn a_book_it_holds_is_answered_from_its_shelf_and_any_other_from_a_lookup() {
    let (lazylibrarian, http) = lazylibrarian(&found());
    let held = lazylibrarian
        .candidate(BookUnit::Book, &book("OL1W", "Dune", "Frank Herbert"))
        .await
        .ok()
        .flatten();
    assert_eq!(
        held.map(|one| (one.year, one.state, one.approximate)),
        Some((Some(1965), CandidateState::Here, false))
    );
    assert!(!http.asked_for("findBook"));
    let reference = book("OL2W", "Children of Dune", "Frank Herbert");
    let found = lazylibrarian
        .candidate(BookUnit::Book, &reference)
        .await
        .ok()
        .flatten();
    assert_eq!(found.map(|one| one.reference), Some(reference));
    let mut searches = sent(&http);
    searches.retain(|one| one.contains("cmd=findBook"));
    searches.sort();
    assert_eq!(
        searches,
        ["%22Children+of+Dune%22", "Children+of+Dune+Frank+Herbert"]
            .map(|name| format!("/api?cmd=findBook&name={name}&apikey={KEY}"))
    );
    for missing in [book("OL9W", "Gone", ""), "OL1W".to_owned(), String::new()] {
        assert_eq!(
            lazylibrarian.candidate(BookUnit::Book, &missing).await.ok(),
            Some(None)
        );
    }
}

fn catalogue(by_title: Answer, with_author: Answer) -> (super::LazyLibrarian, Arc<Fake>) {
    answering(vec![
        ("cmd=findBook&name=%22", by_title),
        ("cmd=findBook&name=", with_author),
        ("cmd=getAllBooks", said("[]")),
        ("name=EBOOK_TAB", said("[1]")),
        ("name=AUDIO_TAB", said("[1]")),
    ])
}

#[tokio::test]
async fn a_book_either_search_finds_is_found_and_only_by_its_own_id() {
    let failed = || Answer::unreached("timed out");
    let wanted = book("OL2W", "Children of Dune", "Frank Herbert");
    let gone = book("OL9W", "Children of Dune", "Frank Herbert");
    for (by_title, with_author, asked, expected) in [
        (said(&found()), said("[]"), &wanted, true),
        (said("[]"), said(&found()), &wanted, true),
        (said(&found()), failed(), &wanted, true),
        (failed(), said(&found()), &wanted, true),
        (said(&found()), said(&found()), &gone, false),
    ] {
        let (lazylibrarian, _) = catalogue(by_title, with_author);
        let one = lazylibrarian.candidate(BookUnit::Book, asked).await;
        assert_eq!(one.ok().map(|one| one.is_some()), Some(expected));
    }
}

#[tokio::test]
async fn a_book_neither_search_finds_is_not_called_unknown_where_one_of_them_failed() {
    let failed = || Answer::unreached("timed out");
    let wanted = book("OL2W", "Children of Dune", "Frank Herbert");
    for (by_title, with_author) in [(failed(), said("[]")), (said("[]"), failed())] {
        let (lazylibrarian, _) = catalogue(by_title, with_author);
        assert!(lazylibrarian
            .candidate(BookUnit::Book, &wanted)
            .await
            .is_err());
    }
}

#[tokio::test]
async fn a_search_is_given_the_time_a_slow_source_takes() {
    let (lazylibrarian, http) = catalogue(said("[]"), said("[]"));
    let _ = lazylibrarian.lookup(BookUnit::Book, "dune", None).await;
    let _ = lazylibrarian
        .candidate(BookUnit::Book, &book("OL9W", "Say \"Dune\"", "Nobody"))
        .await;
    let searches: Vec<_> = http
        .requests()
        .into_iter()
        .filter(|one| one.url.contains("cmd=findBook"))
        .collect();
    assert!(searches
        .iter()
        .any(|one| one.url.contains("name=%22Say++Dune+%22&")));
    let waits: Vec<_> = searches.iter().map(|one| one.deadline).collect();
    assert_eq!(waits, [Some(FINDING_WITHIN); 3]);
}

#[tokio::test]
async fn an_author_is_found_again_by_its_id_or_else_by_its_name() {
    let (lazylibrarian, _) = lazylibrarian(&found());
    for (id, name) in [("OL79A", "Frank Herbert"), ("-", "Anon Writer")] {
        let one = lazylibrarian
            .candidate(BookUnit::Author, &Reference::composed(id, &[name]))
            .await
            .ok()
            .flatten();
        assert_eq!(
            one.map(|one| (one.name, one.approximate)),
            Some((name.to_owned(), true))
        );
    }
    for (id, name) in [("OL1A", "Frank Herbert"), ("-", "Nobody")] {
        assert_eq!(
            lazylibrarian
                .candidate(BookUnit::Author, &Reference::composed(id, &[name]))
                .await
                .ok(),
            Some(None)
        );
    }
}

#[tokio::test]
async fn a_series_is_found_again_by_its_name_where_the_books_found_name_series() {
    let reference = Reference::composed("-", &["Dune"]);
    let (unnamed, _) = lazylibrarian(&found());
    assert_eq!(
        unsupported_for(unnamed.candidate(BookUnit::Series, &reference).await).as_deref(),
        Some(NO_SERIES)
    );
    let (named, _) = lazylibrarian(&in_series());
    let one = named
        .candidate(BookUnit::Series, &reference)
        .await
        .ok()
        .flatten();
    assert_eq!(
        one.map(|one| (one.state, one.approximate)),
        Some((CandidateState::Asked, true))
    );
    assert_eq!(
        named
            .candidate(BookUnit::Series, &Reference::composed("-", &["Emma"]))
            .await
            .ok(),
        Some(None)
    );
}

#[tokio::test]
async fn a_book_is_added_queued_in_the_library_its_profile_names_and_searched_for() {
    let (lazylibrarian, http) = lazylibrarian(&found());
    let reference = book("OL2W", "Children of Dune", "Frank Herbert");
    let asked = lazylibrarian
        .request(&ask(BookUnit::Book, reference.clone(), 2, AUDIOBOOKS, true))
        .await
        .ok();
    assert_eq!(asked.map(|one| one.reference), Some(reference));
    let commands: Vec<String> = sent(&http)
        .into_iter()
        .filter(|one| {
            ["addBook", "queueBook", "searchBook", "_DIR"]
                .iter()
                .any(|command| one.contains(command))
        })
        .collect();
    assert_eq!(
        commands,
        [
            format!("/api?cmd=readCFG&name=AUDIO_DIR&group=General&apikey={KEY}"),
            format!("/api?cmd=addBook&id=OL2W&wait=1&apikey={KEY}"),
            format!("/api?cmd=queueBook&id=OL2W&type=AudioBook&apikey={KEY}"),
            format!("/api?cmd=searchBook&id=OL2W&type=AudioBook&apikey={KEY}"),
        ]
    );
    let adding = http
        .requests()
        .into_iter()
        .find(|one| one.url.contains("addBook"));
    assert_eq!(
        adding.and_then(|one| one.deadline),
        Some(Duration::from_secs(40))
    );
}

#[tokio::test]
async fn a_book_it_holds_is_queued_without_being_added_and_searched_for_only_when_asked() {
    let (lazylibrarian, http) = lazylibrarian(&found());
    let reference = book("OL1W", "Dune", "Frank Herbert");
    let asked = lazylibrarian
        .request(&ask(BookUnit::Book, reference, 1, BOOKS, false))
        .await
        .ok();
    assert_eq!(asked.map(|one| one.state), Some(CandidateState::Here));
    assert!(!http.asked_for("addBook") && !http.asked_for("searchBook"));
    assert!(http.asked_for("cmd=queueBook&id=OL1W&type=eBook"));
}

#[tokio::test]
async fn a_search_with_nowhere_to_search_leaves_the_book_wanted() {
    let (lazylibrarian, _) = answering(vec![
        ("cmd=findBook", said(&found())),
        ("cmd=getAllBooks", said(&shelf())),
        ("name=EBOOK_TAB", said("[1]")),
        ("name=AUDIO_TAB", said("[1]")),
        ("name=EBOOK_DIR", said(&format!("[{BOOKS}]"))),
        ("cmd=queueBook", said("OK")),
        (
            "cmd=searchBook",
            said("No search methods set, check config"),
        ),
    ]);
    let reference = book("OL1W", "Dune", "Frank Herbert");
    assert!(lazylibrarian
        .request(&ask(BookUnit::Book, reference, 1, BOOKS, true))
        .await
        .is_ok());
}

#[tokio::test]
async fn a_request_lazylibrarian_does_not_carry_out_is_refused() {
    let reference = book("OL2W", "Children of Dune", "Frank Herbert");
    let cases: [(&str, Answer, String); 4] = [
        (
            "cmd=addBook",
            said("false"),
            NOT_IN_THE_CATALOGUE.to_owned(),
        ),
        (
            "cmd=queueBook",
            said("Invalid id: OL2W"),
            "Invalid id: OL2W".to_owned(),
        ),
        ("cmd=searchBook", said("Unknown"), "Unknown".to_owned()),
        ("cmd=findBook", said("[]"), NOT_IN_THE_CATALOGUE.to_owned()),
    ];
    for (command, answer, why) in cases {
        let http = Fake::by_path(vec![
            (command, answer),
            ("cmd=findBook", said(&found())),
            ("cmd=getAllBooks", said(&shelf())),
            ("name=EBOOK_TAB", said("[1]")),
            ("name=AUDIO_TAB", said("[1]")),
            ("name=EBOOK_DIR", said(&format!("[{BOOKS}]"))),
            ("cmd=addBook", said("true")),
            ("cmd=queueBook", said("OK")),
            ("cmd=searchBook", said("OK")),
        ]);
        let lazylibrarian = super::super::testing::lazylibrarian_in(&http);
        assert_eq!(
            refusal(
                lazylibrarian
                    .request(&ask(BookUnit::Book, reference.clone(), 1, BOOKS, true))
                    .await
            ),
            Some(why)
        );
    }
}

#[tokio::test]
async fn a_profile_folder_or_reference_it_does_not_hold_is_refused() {
    let (lazylibrarian, _) = answering(vec![
        ("name=EBOOK_DIR", said(&format!("[{BOOKS}]"))),
        ("name=AUDIO_DIR", said("[]")),
        ("cmd=getAllBooks", said(&shelf())),
    ]);
    let reference = book("OL2W", "Children of Dune", "Frank Herbert");
    let refused = [
        (
            ask(BookUnit::Book, reference.clone(), 3, BOOKS, true),
            NO_SUCH_PROFILE.to_owned(),
        ),
        (
            ask(BookUnit::Book, reference.clone(), 1, AUDIOBOOKS, true),
            "LazyLibrarian files its eBook library under its own folder, not the one asked"
                .to_owned(),
        ),
        (
            ask(BookUnit::Book, reference, 2, "", true),
            "LazyLibrarian files its AudioBook library under its own folder, not the one asked"
                .to_owned(),
        ),
        (
            ask(BookUnit::Book, "OL2W".to_owned(), 1, BOOKS, true),
            NOT_IN_THE_CATALOGUE.to_owned(),
        ),
    ];
    for (asked, why) in refused {
        assert_eq!(refusal(lazylibrarian.request(&asked).await), Some(why));
    }
}

#[tokio::test]
async fn an_author_or_a_series_is_not_followed_and_nothing_is_removed() {
    let http = Fake::silent();
    let lazylibrarian = super::super::testing::lazylibrarian_in(&http);
    let author = ask(BookUnit::Author, "OL79A~RnJhbms".to_owned(), 1, BOOKS, true);
    let series = ask(BookUnit::Series, "-~RHVuZQ".to_owned(), 1, BOOKS, true);
    assert_eq!(
        [
            unsupported_for(lazylibrarian.request(&author).await),
            unsupported_for(lazylibrarian.request(&series).await),
            unsupported_for(lazylibrarian.remove(BookUnit::Book, "OL1W").await),
        ],
        [
            Some(FOLLOWS_NO_AUTHOR.to_owned()),
            Some(FOLLOWS_NO_SERIES.to_owned()),
            Some(REMOVES_NOTHING.to_owned()),
        ]
    );
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn taking_a_book_back_deletes_no_file_whatever_it_is() {
    let (lazylibrarian, http) = lazylibrarian(&found());
    for unit in [BookUnit::Book, BookUnit::Author, BookUnit::Series] {
        assert_eq!(
            lazylibrarian.files(unit, "OL1W").await.ok(),
            Some(Vec::new()),
            "{unit:?}"
        );
    }
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn its_libraries_with_a_folder_are_the_profiles_and_root_folders_a_book_is_asked_in() {
    let (both, http) = lazylibrarian(&found());
    assert_eq!(
        both.profiles().await.ok(),
        Some(AskedWith {
            units: vec![CuratedUnit::Book],
            root_folders: vec![BOOKS.to_owned(), AUDIOBOOKS.to_owned()],
            quality: vec![
                Profile {
                    id: 1,
                    name: "eBook".to_owned()
                },
                Profile {
                    id: 2,
                    name: "AudioBook".to_owned()
                },
            ],
            metadata: Vec::new(),
        })
    );
    assert_eq!(
        sent(&http),
        [
            format!("/api?cmd=readCFG&name=EBOOK_DIR&group=General&apikey={KEY}"),
            format!("/api?cmd=readCFG&name=AUDIO_DIR&group=General&apikey={KEY}"),
        ]
    );
    let (one, _) = answering(vec![
        ("name=EBOOK_DIR", said("[]")),
        ("name=AUDIO_DIR", said(&format!("[{AUDIOBOOKS}]"))),
    ]);
    assert_eq!(
        one.profiles()
            .await
            .ok()
            .map(|with| (with.root_folders, with.quality.len())),
        Some((vec![AUDIOBOOKS.to_owned()], 1))
    );
    let (unread, _) = answering(vec![("name=", said("nothing"))]);
    assert_eq!(
        unread.profiles().await.ok().map(|with| with.quality.len()),
        Some(0)
    );
}

#[tokio::test]
async fn a_book_found_is_in_the_format_of_the_libraries_lazylibrarian_shows() {
    let (lazylibrarian, _) = answering(vec![
        ("cmd=findBook", said(&found())),
        ("cmd=getAllBooks", said("[]")),
        ("name=EBOOK_TAB", said("[0]")),
        ("name=AUDIO_TAB", said("[True]")),
    ]);
    let page = lazylibrarian
        .lookup(BookUnit::Author, "dune", None)
        .await
        .ok();
    assert_eq!(
        page.and_then(|page| page.found.first().and_then(|one| one.format.clone())),
        Some("audiobook".to_owned())
    );
}

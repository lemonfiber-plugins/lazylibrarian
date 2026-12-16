use lemonfiber_ports::service::CandidateState;
use serde_json::json;

use super::{household, of_many, Found, Held};

fn found(value: serde_json::Value) -> Found {
    serde_json::from_value(value).unwrap_or_default()
}

fn held(status: &str, audio: &str) -> Held {
    serde_json::from_value(json!({
        "BookID": "OL1W",
        "BookName": "Dune",
        "Status": status,
        "AudioStatus": audio,
    }))
    .unwrap_or_default()
}

#[test]
fn a_found_book_s_year_is_a_number_or_the_four_digits_a_date_begins_with() {
    let years: Vec<Option<u16>> = [
        json!(1965),
        json!("1965-08-01"),
        json!("Chilton Books"),
        json!("65"),
        json!(70000),
        json!(null),
    ]
    .into_iter()
    .map(|published| found(json!({"bookid": "OL1W", "bookpub": published})).year())
    .collect();
    assert_eq!(years, [Some(1965), Some(1965), None, None, None, None]);
}

#[test]
fn only_a_published_cover_is_one() {
    let covers: Vec<Option<String>> = [
        "http://covers.openlibrary.org/b/id/1-M.jpg",
        "https://covers.openlibrary.org/b/id/1-M.jpg",
        "images/nocover.png",
    ]
    .into_iter()
    .map(|image| found(json!({"bookimg": image})).cover())
    .collect();
    assert_eq!(
        covers,
        [
            Some("http://covers.openlibrary.org/b/id/1-M.jpg".to_owned()),
            Some("https://covers.openlibrary.org/b/id/1-M.jpg".to_owned()),
            None
        ]
    );
    assert_eq!(found(json!({})).cover(), None);
}

#[test]
fn a_found_book_is_by_its_author_and_in_the_series_it_names() {
    let one = found(json!({"authorname": "Frank Herbert", "series": " Dune "}));
    assert_eq!(
        (one.by(), one.series_name()),
        (Some("Frank Herbert"), Some("Dune"))
    );
    for series in [json!(""), json!([]), json!(null)] {
        let none = found(json!({"authorname": "", "series": series}));
        assert_eq!((none.by(), none.series_name()), (None, None));
    }
}

#[test]
fn a_held_book_is_here_asked_for_or_neither_in_either_library() {
    let states: Vec<CandidateState> = [
        ("Open", "Skipped"),
        ("Skipped", "Have"),
        ("Wanted", "Skipped"),
        ("Skipped", "Snatched"),
        ("Skipped", "Seeding"),
        ("Skipped", "Ignored"),
    ]
    .into_iter()
    .map(|(status, audio)| held(status, audio).state())
    .collect();
    assert_eq!(
        states,
        [
            CandidateState::Here,
            CandidateState::Here,
            CandidateState::Asked,
            CandidateState::Asked,
            CandidateState::Asked,
            CandidateState::MayAsk,
        ]
    );
    assert_eq!(Held::default().state(), CandidateState::MayAsk);
}

#[test]
fn a_held_book_has_a_file_in_each_library_it_was_added_to_and_the_year_of_its_date() {
    let one: Held = serde_json::from_value(json!({
        "BookID": "OL1W",
        "AuthorName": "Frank Herbert",
        "BookDate": "1965-08-01",
        "BookLibrary": "2026-12-15 10:00:00",
        "AudioLibrary": "",
    }))
    .unwrap_or_default();
    assert_eq!(
        (one.files(), one.year(), one.by()),
        (1, Some(1965), Some("Frank Herbert"))
    );
    assert_eq!((Held::default().files(), Held::default().year()), (0, None));
}

#[test]
fn many_books_are_here_partly_here_asked_for_or_none_of_these() {
    let here = held("Open", "");
    let asked = held("Wanted", "");
    let neither = held("Skipped", "");
    let of = |books: &[&Held]| of_many(books.iter().copied());
    assert_eq!(
        [
            of(&[&here, &here]),
            of(&[&here, &neither]),
            of(&[&asked, &neither]),
            of(&[&neither]),
            of(&[]),
        ],
        [
            CandidateState::Here,
            CandidateState::PartlyHere,
            CandidateState::Asked,
            CandidateState::MayAsk,
            CandidateState::MayAsk,
        ]
    );
}

#[test]
fn the_household_files_books_in_the_libraries_it_shows() {
    assert_eq!(
        [
            household(true, true),
            household(true, false),
            household(false, true),
            household(false, false),
        ],
        ["both", "ebook", "audiobook", "ebook"]
    );
}

#[test]
fn a_held_book_is_in_the_formats_it_is_kept_in_or_else_the_household_s() {
    let formats: Vec<&str> = [
        ("Open", "Wanted"),
        ("Have", "Skipped"),
        ("Ignored", "Snatched"),
        ("Skipped", "Skipped"),
    ]
    .into_iter()
    .map(|(status, audio)| held(status, audio).format("both"))
    .collect();
    assert_eq!(formats, ["both", "ebook", "audiobook", "both"]);
}

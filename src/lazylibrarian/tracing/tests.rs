use lemonfiber_fixtures::http::Fake;
use lemonfiber_ports::media::TitleKind;
use lemonfiber_ports::service::stage::{Outcome, Stage};
use lemonfiber_ports::service::{
    CuratorId, FoundItem, Fulfilling as _, Pipeline as _, QueueItem, StuckItem, TraceEvent,
};

use super::super::curating::BOOKS_ALONE;
use super::super::testing::{
    answering, lazylibrarian_in, refusal, said, sent, unsupported_for, KEY,
};

const SHELF: &str = r#"[
    {"BookID": "OL2W", "BookName": "Persuasion", "Status": "Skipped", "AudioStatus": "Skipped"},
    {"BookID": "OL1W", "BookName": "Pride and Prejudice", "BookDate": "1813-01-28",
     "Status": "Snatched", "AudioStatus": "Skipped", "BookLibrary": null},
    {"BookID": "", "BookName": "Nameless", "Status": "Wanted"},
    {"BookID": "OL3W", "BookName": "Emma", "Status": "Open",
     "BookLibrary": "2026-12-15 10:00:00"}
]"#;

const HISTORY: &str = r#"[
    {"BookID": "OL1W", "Status": "Failed", "NZBtitle": "Pride and Prejudice [EPUB]"},
    {"BookID": "OL3W", "Status": "Processed", "NZBtitle": "Emma [EPUB]"},
    {"BookID": "OL1W", "Status": "Matched", "NZBtitle": "Pride and Prejudice [MOBI]"},
    {"BookID": "OL1W", "Status": "Aborted", "NZBtitle": "Pride and Prejudice [PDF]"},
    {"BookID": "OL1W", "Status": "Seeding", "NZBtitle": "Pride and Prejudice [AZW3]"},
    {"BookID": "OL1W", "Status": "Snatched", "NZBtitle": "Pride and Prejudice [M4B]"},
    {"BookID": null, "Status": "Aborted", "NZBtitle": "A magazine"},
    {"BookID": "OL9W", "Status": "Aborted", "NZBtitle": "A book no longer held"}
]"#;

fn book(id: &str, title: &str, year: Option<u16>, monitored: bool, filed: bool) -> FoundItem {
    FoundItem {
        id: CuratorId::from(id),
        title: title.to_owned(),
        year,
        monitored,
        has_file: Some(filed),
        reference: None,
    }
}

fn event(outcome: Outcome) -> TraceEvent {
    TraceEvent {
        outcome,
        at: None,
        part: None,
    }
}

fn queued(stage: Stage, stuck: bool) -> QueueItem {
    QueueItem {
        part: None,
        stage,
        stuck,
    }
}

#[tokio::test]
async fn its_library_is_every_book_it_names_by_an_id_those_asked_for_or_filed_first() {
    let (lazylibrarian, http) = answering(vec![("cmd=getAllBooks", said(SHELF))]);
    assert_eq!(
        lazylibrarian.library(TitleKind::Books).await.ok(),
        Some(vec![
            book("OL1W", "Pride and Prejudice", Some(1813), true, false),
            book("OL3W", "Emma", None, true, true),
            book("OL2W", "Persuasion", None, false, false),
        ])
    );
    assert_eq!(sent(&http), [format!("/api?cmd=getAllBooks&apikey={KEY}")]);
}

#[tokio::test]
async fn a_term_finds_the_books_whose_title_holds_it_whatever_their_case() {
    let (lazylibrarian, _) = answering(vec![("cmd=getAllBooks", said(SHELF))]);
    assert_eq!(
        lazylibrarian
            .find_items(TitleKind::Books, "pride AND prejudice")
            .await
            .ok(),
        Some(vec![book(
            "OL1W",
            "Pride and Prejudice",
            Some(1813),
            true,
            false
        )])
    );
}

#[tokio::test]
async fn a_book_s_history_is_each_release_sent_for_it_newest_first() {
    let (lazylibrarian, http) = answering(vec![("cmd=getHistory", said(HISTORY))]);
    assert_eq!(
        lazylibrarian
            .item_history(TitleKind::Books, &CuratorId::from("OL1W"))
            .await
            .ok(),
        Some(vec![
            event(Outcome::Grabbed),
            event(Outcome::Grabbed),
            event(Outcome::DownloadFailed),
            event(Outcome::Grabbed),
            event(Outcome::DownloadFailed),
            event(Outcome::Grabbed),
        ])
    );
    assert_eq!(sent(&http), [format!("/api?cmd=getHistory&apikey={KEY}")]);
    assert_eq!(
        lazylibrarian
            .item_history(TitleKind::Books, &CuratorId::from("OL3W"))
            .await
            .ok(),
        Some(vec![event(Outcome::Imported), event(Outcome::Grabbed)])
    );
}

#[tokio::test]
async fn a_book_s_queue_is_each_release_still_with_the_download_client() {
    let (lazylibrarian, _) = answering(vec![("cmd=getHistory", said(HISTORY))]);
    assert_eq!(
        lazylibrarian
            .item_queue(TitleKind::Books, &CuratorId::from("OL1W"))
            .await
            .ok(),
        Some(vec![
            queued(Stage::Grabbed, false),
            queued(Stage::Downloaded, false),
            queued(Stage::Downloading, true),
        ])
    );
    assert_eq!(
        lazylibrarian
            .item_queue(TitleKind::Books, &CuratorId::from("OL3W"))
            .await
            .ok(),
        Some(Vec::new())
    );
}

#[tokio::test]
async fn a_book_is_one_part_so_it_has_none() {
    let http = Fake::silent();
    let lazylibrarian = lazylibrarian_in(&http);
    assert_eq!(
        lazylibrarian
            .item_parts(TitleKind::Books, &CuratorId::from("OL1W"), None)
            .await
            .ok(),
        Some(Vec::new())
    );
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_book_the_download_client_failed_is_stuck_once_by_its_title() {
    let (lazylibrarian, http) = answering(vec![
        ("cmd=getHistory", said(HISTORY)),
        ("cmd=getAllBooks", said(SHELF)),
    ]);
    assert_eq!(
        lazylibrarian.stuck_items(TitleKind::Books).await.ok(),
        Some(vec![StuckItem {
            title: "Pride and Prejudice".to_owned(),
            stage: Stage::Downloading,
            queued: None,
            title_id: Some(CuratorId::from("OL1W")),
            release: None,
        }])
    );
    assert_eq!(
        sent(&http),
        [
            format!("/api?cmd=getHistory&apikey={KEY}"),
            format!("/api?cmd=getAllBooks&apikey={KEY}"),
        ]
    );
}

#[tokio::test]
async fn nothing_is_stuck_where_no_release_was_failed_and_its_books_are_not_read() {
    let (lazylibrarian, http) = answering(vec![(
        "cmd=getHistory",
        said(r#"[{"BookID": "OL1W", "Status": "Snatched"}]"#),
    )]);
    assert_eq!(
        lazylibrarian.stuck_items(TitleKind::Books).await.ok(),
        Some(Vec::new())
    );
    assert_eq!(sent(&http), [format!("/api?cmd=getHistory&apikey={KEY}")]);
}

#[tokio::test]
async fn a_book_is_searched_for_again_by_its_id_wherever_lazylibrarian_can_search() {
    for answer in ["OK", "No search methods set, check config"] {
        let (lazylibrarian, http) = answering(vec![("cmd=searchBook", said(answer))]);
        assert!(lazylibrarian
            .search(TitleKind::Books, &CuratorId::from("OL1W"))
            .await
            .is_ok());
        assert_eq!(
            sent(&http),
            [format!("/api?cmd=searchBook&id=OL1W&apikey={KEY}")]
        );
    }
    let (lazylibrarian, _) = answering(vec![("cmd=searchBook", said("Missing parameter: id"))]);
    assert_eq!(
        refusal(
            lazylibrarian
                .search(TitleKind::Books, &CuratorId::from("OL1W"))
                .await
        )
        .as_deref(),
        Some("Missing parameter: id")
    );
}

#[tokio::test]
async fn no_kind_but_books_is_traced_or_searched_and_nothing_is_asked() {
    let http = Fake::silent();
    let lazylibrarian = lazylibrarian_in(&http);
    let music = TitleKind::Music;
    let id = CuratorId::from("OL1W");
    for detail in [
        unsupported_for(lazylibrarian.library(music).await),
        unsupported_for(lazylibrarian.find_items(music, "Dune").await),
        unsupported_for(lazylibrarian.item_history(music, &id).await),
        unsupported_for(lazylibrarian.item_queue(music, &id).await),
        unsupported_for(lazylibrarian.item_parts(music, &id, None).await),
        unsupported_for(lazylibrarian.stuck_items(music).await),
        unsupported_for(lazylibrarian.search(music, &id).await),
    ] {
        assert_eq!(detail.as_deref(), Some(BOOKS_ALONE));
    }
    assert!(http.requests().is_empty());
}

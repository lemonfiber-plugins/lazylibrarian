use lemonfiber_fixtures::http::Fake;
use lemonfiber_ports::media::{Format, Kind, TitleKind};
use lemonfiber_ports::service::{
    AddPlan, Carried, Carrying as _, Catalogue as _, CatalogueEntry, Category, Credential,
    CuratedTitle, CustomFormats as _, DownloadClient, Fulfilling as _, Identity, Importing as _,
    Maintenance as _, MusicQuality as _, Pipeline as _, Protocol, QualityReleases as _,
    Queues as _, Record, Recounting as _, RootFolder, TitleRequest,
};
use lemonfiber_ports::Client as _;

use super::super::testing::{
    answering, lazylibrarian_in, said, sent, unsupported_for, KEY, VERSION,
};
use super::{
    BOOKS_ALONE, NOT_RECOUNTED, NO_CLIENTS, NO_FOLDERS, NO_FORMATS, NO_HARDLINKS, NO_MUSIC,
    NO_NUMBERS, NO_PROFILES, NO_QUEUE, NO_RECORDS, NO_RELEASES, NO_UPGRADES,
};

const NONE_WANTED: &str = "[]";

const ONE_WANTED: &str = r#"[{"BookID": "OL1W", "BookName": "Dune", "Status": "Wanted"}]"#;

fn client() -> DownloadClient {
    DownloadClient {
        name: "SABnzbd".to_owned(),
        host: "sabnzbd".to_owned(),
        port: 8080,
        protocol: Protocol("sabnzbd".to_owned()),
        credential: Credential::ApiKey("the-client-key".to_owned()),
        category: Category {
            field: "category".to_owned(),
            value: "books".to_owned(),
        },
    }
}

fn plan() -> AddPlan {
    AddPlan {
        root_folder: "/data/media/books".to_owned(),
        quality_profile: 1,
    }
}

fn entry() -> CatalogueEntry {
    CatalogueEntry {
        title: "Dune".to_owned(),
        year: None,
        reference: 1,
        held_as: None,
    }
}

fn asked_for() -> TitleRequest {
    TitleRequest {
        reference: 1,
        root_folder: "/data/media/books".to_owned(),
        quality_profile: 1,
        seasons: Vec::new(),
        anime: false,
        later_seasons: false,
        search: true,
    }
}

fn carried() -> Carried {
    Carried {
        name: "Frank Herbert".to_owned(),
        profile: None,
        folder: None,
        rest: String::new(),
    }
}

#[tokio::test]
async fn it_is_lazylibrarian_at_the_version_it_names() {
    let (lazylibrarian, http) = answering(vec![("cmd=getCurrentVersion", said(VERSION))]);
    assert_eq!(
        lazylibrarian.identity().await.ok(),
        Some(Identity {
            name: "LazyLibrarian".to_owned(),
            version: "a0144759".to_owned(),
        })
    );
    assert_eq!(
        sent(&http),
        [format!("/api?cmd=getCurrentVersion&apikey={KEY}")]
    );
}

#[tokio::test]
async fn it_wants_something_while_a_book_or_an_audiobook_is_wanted() {
    let (ebook, http) = answering(vec![("status=Wanted", said(ONE_WANTED))]);
    assert_eq!(ebook.wanting().await.ok(), Some(true));
    assert_eq!(
        sent(&http),
        [format!(
            "/api?cmd=getAllBooks&status=Wanted&limit=1&apikey={KEY}"
        )]
    );
    let (audio, http) = answering(vec![
        ("&status=Wanted", said(NONE_WANTED)),
        ("audiostatus=Wanted", said(ONE_WANTED)),
    ]);
    assert_eq!(audio.wanting().await.ok(), Some(true));
    assert_eq!(
        sent(&http).last(),
        Some(&format!(
            "/api?cmd=getAllBooks&audiostatus=Wanted&limit=1&apikey={KEY}"
        ))
    );
    let (neither, _) = answering(vec![("cmd=getAllBooks", said(NONE_WANTED))]);
    assert_eq!(neither.wanting().await.ok(), Some(false));
}

#[tokio::test]
async fn its_books_are_its_titles_and_no_other_kind_is() {
    let (lazylibrarian, _) = answering(vec![(
        "cmd=getAllBooks",
        said(
            r#"[{"BookID": "OL1W", "BookName": "Dune", "BookDate": "1965-08-01",
                 "Status": "Open", "AudioStatus": "Snatched",
                 "BookLibrary": "2026-12-15 10:00:00", "AudioLibrary": null},
                {"BookID": "OL2W", "BookName": "Emma", "Status": "Skipped"}]"#,
        ),
    )]);
    assert_eq!(
        lazylibrarian.titles(TitleKind::Books).await.ok(),
        Some(vec![
            CuratedTitle {
                reference: 0,
                id: None,
                title: "Dune".to_owned(),
                year: Some(1965),
                monitored: true,
                files: 1,
                seasons: Vec::new(),
            },
            CuratedTitle {
                reference: 0,
                id: None,
                title: "Emma".to_owned(),
                year: None,
                monitored: false,
                files: 0,
                seasons: Vec::new(),
            },
        ])
    );
    assert_eq!(
        unsupported_for(lazylibrarian.titles(TitleKind::Music).await).as_deref(),
        Some(BOOKS_ALONE)
    );
    assert_eq!(
        unsupported_for(lazylibrarian.titles(TitleKind::Books).await),
        None
    );
}

#[tokio::test]
async fn it_counts_the_search_providers_switched_on() {
    let (lazylibrarian, http) = answering(vec![(
        "cmd=listProviders",
        said(
            r#"{"newznab": [{"NAME": "a", "ENABLED": "1"}, {"NAME": "b", "ENABLED": ""}, {}],
                "torznab": [{"NAME": "c", "ENABLED": true}, {"NAME": "d", "ENABLED": false}],
                "rss": [{"NAME": "e", "ENABLED": 1}],
                "irc": "none"}"#,
        ),
    )]);
    assert_eq!(lazylibrarian.indexer_count().await.ok(), Some(2));
    assert_eq!(
        sent(&http),
        [format!("/api?cmd=listProviders&apikey={KEY}")]
    );
}

fn nothing_asked(said: Vec<(Option<String>, &str)>, http: &Fake) {
    for (detail, expected) in said {
        assert_eq!(detail.as_deref(), Some(expected));
    }
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn its_download_clients_folders_and_profiles_are_unsupported() {
    let http = Fake::silent();
    let lazylibrarian = lazylibrarian_in(&http);
    nothing_asked(
        vec![
            (
                unsupported_for(lazylibrarian.register_download_client(&client()).await),
                NO_CLIENTS,
            ),
            (
                unsupported_for(lazylibrarian.update_download_client("1", &client()).await),
                NO_CLIENTS,
            ),
            (
                unsupported_for(lazylibrarian.set_client_field("1", "host", None).await),
                NO_CLIENTS,
            ),
            (
                unsupported_for(lazylibrarian.forget_download_client("1").await),
                NO_CLIENTS,
            ),
            (
                unsupported_for(lazylibrarian.test_download_clients().await),
                NO_CLIENTS,
            ),
            (
                unsupported_for(lazylibrarian.download_clients().await),
                NO_CLIENTS,
            ),
            (
                unsupported_for(
                    lazylibrarian
                        .register_root_folder(&RootFolder {
                            path: "/data/media/books".to_owned(),
                            media_type: "books".to_owned(),
                        })
                        .await,
                ),
                NO_FOLDERS,
            ),
            (
                unsupported_for(lazylibrarian.root_folders().await),
                NO_FOLDERS,
            ),
            (
                unsupported_for(lazylibrarian.quality_profiles().await),
                NO_PROFILES,
            ),
        ],
        &http,
    );
}

#[tokio::test]
async fn its_catalogue_of_series_and_films_and_its_upgrades_and_formats_are_unsupported() {
    let http = Fake::silent();
    let lazylibrarian = lazylibrarian_in(&http);
    let books = TitleKind::Books;
    nothing_asked(
        vec![
            (
                unsupported_for(lazylibrarian.lookup(Kind::Tv, "Dune").await),
                BOOKS_ALONE,
            ),
            (
                unsupported_for(lazylibrarian.add_plan(Kind::Tv).await),
                BOOKS_ALONE,
            ),
            (
                unsupported_for(lazylibrarian.add(Kind::Tv, &entry(), &plan()).await),
                BOOKS_ALONE,
            ),
            (
                unsupported_for(lazylibrarian.search_upgrades(books).await),
                NO_UPGRADES,
            ),
            (
                unsupported_for(lazylibrarian.cutoff_unmet(books).await),
                NO_UPGRADES,
            ),
            (
                unsupported_for(lazylibrarian.custom_formats().await),
                NO_FORMATS,
            ),
            (
                unsupported_for(lazylibrarian.remove_custom_format(1).await),
                NO_FORMATS,
            ),
            (
                unsupported_for(lazylibrarian.matched("Dune.epub").await),
                NO_FORMATS,
            ),
        ],
        &http,
    );
}

#[tokio::test]
async fn hard_links_records_its_queue_releases_and_music_are_unsupported() {
    let http = Fake::silent();
    let lazylibrarian = lazylibrarian_in(&http);
    let books = TitleKind::Books;
    nothing_asked(
        vec![
            (
                unsupported_for(lazylibrarian.hardlinks().await),
                NO_HARDLINKS,
            ),
            (
                unsupported_for(lazylibrarian.set_hardlinks(true).await),
                NO_HARDLINKS,
            ),
            (
                unsupported_for(lazylibrarian.records(Record::Author).await),
                NO_RECORDS,
            ),
            (
                unsupported_for(lazylibrarian.carry(Record::Author, &carried()).await),
                NO_RECORDS,
            ),
            (unsupported_for(lazylibrarian.queue().await), NO_QUEUE),
            (
                unsupported_for(lazylibrarian.probe_releases(books).await),
                NO_RELEASES,
            ),
            (
                unsupported_for(lazylibrarian.apply_music_format(Format::Lossless).await),
                NO_MUSIC,
            ),
        ],
        &http,
    );
}

#[tokio::test]
async fn every_operation_on_a_numbered_title_and_its_events_are_unsupported() {
    let http = Fake::silent();
    let lazylibrarian = lazylibrarian_in(&http);
    let books = TitleKind::Books;
    nothing_asked(
        vec![
            (
                unsupported_for(lazylibrarian.library(books).await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.find_items(books, "Dune").await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.item_history(books, 1).await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.item_queue(books, 1).await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.item_parts(books, 1, None).await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.stuck_items(books).await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.catalogued(Kind::Tv, 1).await),
                BOOKS_ALONE,
            ),
            (
                unsupported_for(lazylibrarian.held_title(Kind::Tv, 1).await),
                BOOKS_ALONE,
            ),
            (
                unsupported_for(lazylibrarian.request(Kind::Tv, &asked_for()).await),
                BOOKS_ALONE,
            ),
            (
                unsupported_for(lazylibrarian.search(books, 1).await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.remove(Kind::Tv, 1).await),
                BOOKS_ALONE,
            ),
            (
                unsupported_for(lazylibrarian.downloading(books).await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.unqueue(books, 1, true).await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.grab(books, 1, "Dune.epub").await),
                NO_NUMBERS,
            ),
            (
                unsupported_for(lazylibrarian.events(None, None, None, None).await),
                NOT_RECOUNTED,
            ),
        ],
        &http,
    );
}

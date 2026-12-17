use lemonfiber_fixtures::http::Answer;
use lemonfiber_ports::service::{AggregatorAt, KnownAggregator, Protocol, PullsIndexers as _};

use super::super::testing::{answering, refusal, said, sent, unsupported_for, KEY};
use super::{named, source_of, Source};

const PROWLARR: &str = "http://prowlarr:9696";

const PROWLARR_KEY: &str = "the-prowlarr-key";

const ADDED: &str =
    r#"{"Success": true, "Data": "Added", "Error": {"Code": 200, "Message": "OK"}}"#;

const INDEXERS: &str = r#"[
    {"id": 1, "name": "Books Usenet", "enable": true, "protocol": "usenet"},
    {"id": 2, "name": "Books Torrents", "enable": true, "protocol": "torrent"},
    {"id": 3, "name": "Switched Off", "enable": false, "protocol": "usenet"}
]"#;

fn listed(newznabs: &str) -> Answer {
    said(&format!(
        r#"{{"Success": true, "Data": {{"Newznabs": [{newznabs}], "Torznabs": []}}, "Error": {{"Code": 200, "Message": "OK"}}}}"#
    ))
}

fn entry(name: &str, host: &str, key: &str) -> String {
    format!(r#"{{"Name": "{name}", "Host": "{host}", "Apikey": "{key}", "Enabled": 1}}"#)
}

fn switched(usenet: &str) -> Vec<(&'static str, Answer)> {
    vec![
        ("name=NZB_DOWNLOADER_SABNZBD&", said(&format!("[{usenet}]"))),
        ("cmd=readCFG", said("[0]")),
    ]
}

fn prowlarr() -> AggregatorAt {
    AggregatorAt {
        name: "Prowlarr".to_owned(),
        url: PROWLARR.to_owned(),
        protocol: Protocol("servarr".to_owned()),
        key: PROWLARR_KEY.to_owned(),
    }
}

fn asked(command: &str, fields: &[(&str, &str)]) -> String {
    let mut query = vec![("cmd", command)];
    query.extend_from_slice(fields);
    query.push(("apikey", KEY));
    format!(
        "/api?{}",
        lemonfiber_adapter_kit::endpoint::form_encoded(&query)
    )
}

fn provider_commands(http: &lemonfiber_fixtures::http::Fake) -> Vec<String> {
    sent(http)
        .into_iter()
        .filter(|one| one.contains("Provider") && !one.contains("cmd=listNabProviders"))
        .collect()
}

#[tokio::test]
async fn each_enabled_prowlarr_indexer_of_a_kind_it_downloads_is_added_as_its_own_provider() {
    let mut routes = vec![
        ("/api/v1/indexer", said(INDEXERS)),
        (
            "cmd=listNabProviders",
            listed(&entry("Mine", "http://elsewhere/api", "theirs")),
        ),
        ("cmd=addProvider", said(ADDED)),
    ];
    routes.extend(switched("1"));
    let (lazylibrarian, http) = answering(routes);

    assert!(lazylibrarian.add_aggregator(&prowlarr()).await.is_ok());

    assert_eq!(
        provider_commands(&http),
        [asked(
            "addProvider",
            &[
                ("type", "newznab"),
                ("name", "Books Usenet (lemonfiber via Prowlarr #1)"),
                ("HOST", "http://prowlarr:9696/1/api"),
                ("prov_apikey", PROWLARR_KEY),
                ("enabled", "1"),
            ]
        )]
    );
    let read: Vec<(String, Vec<(String, String)>)> = http
        .requests()
        .into_iter()
        .filter(|one| one.url.starts_with(PROWLARR))
        .map(|one| (one.url, one.headers))
        .collect();
    assert_eq!(
        read,
        [(
            format!("{PROWLARR}/api/v1/indexer"),
            vec![("X-Api-Key".to_owned(), PROWLARR_KEY.to_owned())]
        )]
    );
}

#[tokio::test]
async fn nothing_is_added_for_a_kind_it_holds_no_client_for() {
    let mut routes = vec![
        ("/api/v1/indexer", said(INDEXERS)),
        ("cmd=listNabProviders", listed("")),
        ("cmd=addProvider", said(ADDED)),
    ];
    routes.extend(switched("0"));
    let (lazylibrarian, http) = answering(routes);

    assert!(lazylibrarian.add_aggregator(&prowlarr()).await.is_ok());
    assert!(provider_commands(&http).is_empty());
}

const PLANTED: &str = "Planted (lemonfiber via Prowlarr #3)";

fn held_beside_the_operators() -> String {
    [
        entry(
            "Old Name (lemonfiber via Prowlarr #1)",
            "http://prowlarr:9696/1/api",
            PROWLARR_KEY,
        ),
        entry(
            "Gone (lemonfiber via Prowlarr #4)",
            "http://prowlarr:9696/4/api",
            PROWLARR_KEY,
        ),
        entry("Mine", "http://prowlarr:9696/9/api", "theirs"),
        entry(
            "Theirs (lemonfiber fan)",
            "http://prowlarr:9696/api",
            "theirs",
        ),
        entry(PLANTED, "http://elsewhere:9696/3/api", "planted"),
    ]
    .join(",")
}

#[tokio::test]
async fn pulling_again_renames_moves_and_deletes_only_its_own_providers() {
    let mut routes = vec![
        ("/api/v1/indexer", said(INDEXERS)),
        ("cmd=listNabProviders", listed(&held_beside_the_operators())),
        ("cmd=changeProvider", said(ADDED)),
        ("cmd=delProvider", said(ADDED)),
    ];
    routes.extend(switched("1"));
    let (lazylibrarian, http) = answering(routes);

    assert!(lazylibrarian.add_aggregator(&prowlarr()).await.is_ok());
    assert!(lazylibrarian.pull().await.is_ok());

    let followed = [
        asked(
            "changeProvider",
            &[
                ("name", "Old Name (lemonfiber via Prowlarr #1)"),
                ("providertype", "newznab"),
                ("altername", "Books Usenet (lemonfiber via Prowlarr #1)"),
                ("HOST", "http://prowlarr:9696/1/api"),
                ("prov_apikey", PROWLARR_KEY),
            ],
        ),
        asked(
            "delProvider",
            &[
                ("name", "Gone (lemonfiber via Prowlarr #4)"),
                ("providertype", "newznab"),
            ],
        ),
    ];
    assert_eq!(
        provider_commands(&http),
        [followed.clone(), followed].concat()
    );
}

#[tokio::test]
async fn only_an_aggregator_lemonfiber_handed_it_is_read_and_sent_its_key() {
    let mut routes = vec![
        ("/api/v1/indexer", said(INDEXERS)),
        ("cmd=listNabProviders", listed(&held_beside_the_operators())),
        ("cmd=changeProvider", said(ADDED)),
        ("cmd=delProvider", said(ADDED)),
    ];
    routes.extend(switched("1"));
    let (lazylibrarian, http) = answering(routes);

    assert!(lazylibrarian.pull().await.is_ok());
    assert!(http.requests().is_empty());

    assert!(lazylibrarian.add_aggregator(&prowlarr()).await.is_ok());
    assert!(lazylibrarian.pull().await.is_ok());
    let requests = http.requests();
    assert!(
        requests
            .iter()
            .all(|one| !one.url.starts_with("http://elsewhere")),
        "{requests:?}"
    );
    assert!(requests
        .iter()
        .filter(|one| one.url.starts_with(PROWLARR))
        .all(|one| one.headers == [("X-Api-Key".to_owned(), PROWLARR_KEY.to_owned())]));
    assert!(provider_commands(&http)
        .iter()
        .all(|one| !one.contains("Planted") && !one.contains("planted")));
}

#[tokio::test]
async fn a_provider_already_as_wanted_is_left_alone() {
    let held = entry(
        "Books Usenet (lemonfiber via Prowlarr #1)",
        "http://prowlarr:9696/1/api",
        PROWLARR_KEY,
    );
    let mut routes = vec![
        ("/api/v1/indexer", said(INDEXERS)),
        ("cmd=listNabProviders", listed(&held)),
    ];
    routes.extend(switched("1"));
    let (lazylibrarian, http) = answering(routes);

    assert!(lazylibrarian.add_aggregator(&prowlarr()).await.is_ok());
    assert!(lazylibrarian.pull().await.is_ok());
    assert!(provider_commands(&http).is_empty());
}

#[tokio::test]
async fn an_nzbhydra2_is_one_newznab_provider() {
    let mut routes = vec![
        ("cmd=listNabProviders", listed("")),
        ("cmd=addProvider", said(ADDED)),
    ];
    routes.extend(switched("1"));
    let (lazylibrarian, http) = answering(routes);
    let hydra = AggregatorAt {
        name: "NZBHydra2".to_owned(),
        url: "http://nzbhydra2:5076/".to_owned(),
        protocol: Protocol("nzbhydra2".to_owned()),
        key: "the-hydra-key".to_owned(),
    };

    assert!(lazylibrarian.add_aggregator(&hydra).await.is_ok());
    assert_eq!(
        provider_commands(&http),
        [asked(
            "addProvider",
            &[
                ("type", "newznab"),
                ("name", "NZBHydra2 (lemonfiber)"),
                ("HOST", "http://nzbhydra2:5076/api"),
                ("prov_apikey", "the-hydra-key"),
                ("enabled", "1"),
            ]
        )]
    );
}

#[tokio::test]
async fn an_nzbhydra2_already_held_as_wanted_is_left_alone() {
    let held = entry(
        "NZBHydra2 (lemonfiber)",
        "http://nzbhydra2:5076/api",
        "the-hydra-key",
    );
    let mut routes = vec![("cmd=listNabProviders", listed(&held))];
    routes.extend(switched("1"));
    let (lazylibrarian, http) = answering(routes);
    let hydra = AggregatorAt {
        name: "NZBHydra2".to_owned(),
        url: "http://nzbhydra2:5076".to_owned(),
        protocol: Protocol("nzbhydra2".to_owned()),
        key: "the-hydra-key".to_owned(),
    };

    assert!(lazylibrarian.add_aggregator(&hydra).await.is_ok());
    assert!(lazylibrarian.pull().await.is_ok());
    assert!(provider_commands(&http).is_empty());
}

#[tokio::test]
async fn its_aggregators_are_those_handed_it_and_whether_each_came_with_a_key() {
    let held = [
        entry(
            "A (lemonfiber via Prowlarr #1)",
            "http://prowlarr:9696/1/api",
            PROWLARR_KEY,
        ),
        entry(PLANTED, "http://elsewhere:9696/3/api", "planted"),
    ]
    .join(",");
    let mut routes = vec![
        ("/api/v1/indexer", said("[]")),
        ("cmd=listNabProviders", listed(&held)),
        ("cmd=delProvider", said(ADDED)),
        ("cmd=addProvider", said(ADDED)),
    ];
    routes.extend(switched("1"));
    let (lazylibrarian, _) = answering(routes);
    assert_eq!(lazylibrarian.aggregators().await.ok(), Some(Vec::new()));

    let hydra = AggregatorAt {
        name: "NZBHydra2".to_owned(),
        url: "http://nzbhydra2:5076".to_owned(),
        protocol: Protocol("nzbhydra2".to_owned()),
        key: String::new(),
    };
    assert!(lazylibrarian.add_aggregator(&prowlarr()).await.is_ok());
    assert!(lazylibrarian.add_aggregator(&hydra).await.is_ok());

    assert_eq!(
        lazylibrarian.aggregators().await.ok(),
        Some(vec![
            KnownAggregator {
                id: "http://nzbhydra2:5076".to_owned(),
                url: "http://nzbhydra2:5076".to_owned(),
                keyed: false,
            },
            KnownAggregator {
                id: PROWLARR.to_owned(),
                url: PROWLARR.to_owned(),
                keyed: true,
            },
        ])
    );
}

#[tokio::test]
async fn an_aggregator_of_another_api_is_unsupported_and_nothing_is_asked() {
    let (lazylibrarian, http) = answering(Vec::new());
    let other = AggregatorAt {
        protocol: Protocol("jackett".to_owned()),
        ..prowlarr()
    };
    assert!(unsupported_for(lazylibrarian.add_aggregator(&other).await).is_some());
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_prowlarr_refusing_its_key_adds_nothing_and_names_no_key() {
    let mut routes = vec![
        ("/api/v1/indexer", Answer::reply(401, "")),
        ("cmd=listNabProviders", listed("")),
        ("cmd=addProvider", said(ADDED)),
    ];
    routes.extend(switched("1"));
    let (lazylibrarian, http) = answering(routes);

    let refused = lazylibrarian.add_aggregator(&prowlarr()).await;
    assert!(
        !format!("{refused:?}").contains(PROWLARR_KEY),
        "{refused:?}"
    );
    assert!(refused.is_err());
    assert!(provider_commands(&http).is_empty());
}

#[test]
fn only_a_name_it_gives_reads_as_its_own() {
    let indexer = Source::Indexer {
        aggregator: "Prowlarr (home) #2".to_owned(),
        id: 7,
    };
    for source in [indexer, Source::Hydra] {
        assert_eq!(source_of(&named("An (indexer)", &source)), Some(source));
    }
    for theirs in [
        "Mine",
        "Mine (lemonfiber fan)",
        "Mine (lemonfiber via Prowlarr)",
        "Mine (lemonfiber via Prowlarr #-3)",
        "Mine (lemonfiber via Prowlarr #3",
    ] {
        assert_eq!(source_of(theirs), None, "{theirs}");
    }
}

#[tokio::test]
async fn a_torrent_indexer_is_a_torznab_provider_where_it_holds_a_torrent_client() {
    let (lazylibrarian, http) = answering(vec![
        ("/api/v1/indexer", said(INDEXERS)),
        ("cmd=listNabProviders", listed("")),
        ("cmd=addProvider", said(ADDED)),
        ("name=TOR_DOWNLOADER_QBITTORRENT&", said("[1]")),
        ("cmd=readCFG", said("[0]")),
    ]);

    assert!(lazylibrarian.add_aggregator(&prowlarr()).await.is_ok());
    assert_eq!(
        provider_commands(&http),
        [asked(
            "addProvider",
            &[
                ("type", "torznab"),
                ("name", "Books Torrents (lemonfiber via Prowlarr #2)"),
                ("HOST", "http://prowlarr:9696/2/api"),
                ("prov_apikey", PROWLARR_KEY),
                ("enabled", "1"),
            ]
        )]
    );
}

#[tokio::test]
async fn providers_listed_in_another_shape_are_refused() {
    let (lazylibrarian, _) = answering(vec![(
        "cmd=listNabProviders",
        said(r#"{"Success": true, "Data": "none", "Error": {"Code": 200, "Message": "OK"}}"#),
    )]);
    assert!(refusal(lazylibrarian.add_aggregator(&prowlarr()).await).is_some());
}

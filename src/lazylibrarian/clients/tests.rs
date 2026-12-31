use lemonfiber_fixtures::http::Answer;
use lemonfiber_ports::service::{Category, Credential, DownloadClient, Protocol, RegisteredClient};
use lemonfiber_ports::Client as _;

use super::super::testing::{answering, refusal, said, sent, unsupported_for, KEY};

const DONE: &str = "OK";

fn client(protocol: &str, credential: Credential) -> DownloadClient {
    DownloadClient {
        name: "the client".to_owned(),
        host: "sabnzbd".to_owned(),
        port: 8080,
        protocol: Protocol(protocol.to_owned()),
        credential,
        category: Category {
            field: "category".to_owned(),
            value: "books".to_owned(),
        },
        completed: None,
    }
}

fn keyed() -> DownloadClient {
    client("sabnzbd", Credential::ApiKey("the-client-key".to_owned()))
}

fn signed_in(protocol: &str) -> DownloadClient {
    client(
        protocol,
        Credential::UserPass {
            username: "user".to_owned(),
            password: "pass".to_owned(),
        },
    )
}

fn written(name: &str, group: &str, value: &str) -> String {
    format!("/api?cmd=writeCFG&name={name}&group={group}&value={value}&apikey={KEY}")
}

fn holding(name: &'static str, value: &str) -> (&'static str, Answer) {
    (name, said(&format!("[{value}]")))
}

#[tokio::test]
async fn a_sabnzbd_client_is_written_into_its_slot_and_switched_on() {
    let (lazylibrarian, http) = answering(vec![("cmd=writeCFG", said(DONE))]);
    assert!(lazylibrarian
        .register_download_client(&keyed())
        .await
        .is_ok());
    assert_eq!(
        sent(&http),
        [
            written("SAB_HOST", "SABnzbd", "sabnzbd"),
            written("SAB_PORT", "SABnzbd", "8080"),
            written("SAB_CAT", "SABnzbd", "books"),
            written("SAB_API", "SABnzbd", "the-client-key"),
            written("NZB_DOWNLOADER_SABNZBD", "USENET", "1"),
        ]
    );
}

#[tokio::test]
async fn nzbget_and_qbittorrent_sign_in_with_a_username_and_password() {
    for (protocol, group, prefix, category, switch) in [
        (
            "nzbget",
            "NZBGet",
            "NZBGET",
            "NZBGET_CATEGORY",
            ("NZB_DOWNLOADER_NZBGET", "USENET"),
        ),
        (
            "qbittorrent",
            "QBITTORRENT",
            "QBITTORRENT",
            "QBITTORRENT_LABEL",
            ("TOR_DOWNLOADER_QBITTORRENT", "TORRENT"),
        ),
    ] {
        let (lazylibrarian, http) = answering(vec![("cmd=writeCFG", said(DONE))]);
        assert!(lazylibrarian
            .register_download_client(&signed_in(protocol))
            .await
            .is_ok());
        assert_eq!(
            sent(&http),
            [
                written(&format!("{prefix}_HOST"), group, "sabnzbd"),
                written(&format!("{prefix}_PORT"), group, "8080"),
                written(category, group, "books"),
                written(&format!("{prefix}_USER"), group, "user"),
                written(&format!("{prefix}_PASS"), group, "pass"),
                written(switch.0, switch.1, "1"),
            ],
            "{protocol}"
        );
    }
}

#[tokio::test]
async fn another_client_or_credential_is_unsupported_and_nothing_is_written() {
    let (lazylibrarian, http) = answering(vec![("cmd=writeCFG", said(DONE))]);
    for asked in [
        signed_in("transmission"),
        signed_in("sabnzbd"),
        client("nzbget", Credential::ApiKey("key".to_owned())),
        client("qbittorrent", Credential::ApiKey("key".to_owned())),
    ] {
        assert!(
            unsupported_for(lazylibrarian.register_download_client(&asked).await).is_some(),
            "{asked:?}"
        );
    }
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_refused_write_is_said() {
    let (lazylibrarian, _) =
        answering(vec![("cmd=writeCFG", said("SAB_HOST not found in config"))]);
    assert_eq!(
        refusal(lazylibrarian.register_download_client(&keyed()).await).as_deref(),
        Some("LazyLibrarian did not do what it was asked: not found in config")
    );
}

#[tokio::test]
async fn every_client_switched_on_at_an_address_is_listed_by_its_slot() {
    let (lazylibrarian, _) = answering(vec![
        holding("name=NZB_DOWNLOADER_SABNZBD&", "1"),
        holding("name=SAB_HOST&", "http://sabnzbd/"),
        holding("name=SAB_PORT&", "8080"),
        holding("name=SAB_CAT&", "books"),
        holding("name=NZB_DOWNLOADER_NZBGET&", ""),
        holding("name=TOR_DOWNLOADER_QBITTORRENT&", "1"),
        holding("name=QBITTORRENT_HOST&", ""),
        holding("name=QBITTORRENT_PORT&", "0"),
    ]);
    assert_eq!(
        lazylibrarian.download_clients().await.ok(),
        Some(vec![RegisteredClient {
            id: "sabnzbd".to_owned(),
            host: "sabnzbd".to_owned(),
            port: 8080,
            category: Some(Category {
                field: "category".to_owned(),
                value: "books".to_owned(),
            }),
            completed: None,
        }])
    );
}

#[tokio::test]
async fn a_client_is_updated_only_in_the_slot_it_is_held_in() {
    let (lazylibrarian, http) = answering(vec![("cmd=writeCFG", said(DONE))]);
    assert!(lazylibrarian
        .update_download_client("sabnzbd", &keyed())
        .await
        .is_ok());
    assert_eq!(sent(&http).len(), 5);
    let (lazylibrarian, http) = answering(vec![("cmd=writeCFG", said(DONE))]);
    assert!(refusal(
        lazylibrarian
            .update_download_client("nzbget", &keyed())
            .await
    )
    .is_some());
    assert!(refusal(lazylibrarian.update_download_client("7", &keyed()).await).is_some());
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn only_the_category_of_a_held_client_is_set_alone() {
    let (lazylibrarian, http) = answering(vec![
        ("cmd=writeCFG", said(DONE)),
        holding("name=NZB_DOWNLOADER_SABNZBD&", "1"),
        holding("name=SAB_HOST&", "sabnzbd"),
        holding("name=SAB_PORT&", "8080"),
        holding("name=SAB_CAT&", "books"),
    ]);
    assert!(lazylibrarian
        .set_client_field("sabnzbd", "tvCategory", Some("ebooks"))
        .await
        .is_ok());
    assert_eq!(
        sent(&http).last(),
        Some(&written("SAB_CAT", "SABnzbd", "ebooks"))
    );
    assert!(unsupported_for(
        lazylibrarian
            .set_client_field("sabnzbd", "host", None)
            .await
    )
    .is_some());

    let (lazylibrarian, _) = answering(vec![holding("name=NZB_DOWNLOADER_NZBGET&", "")]);
    assert!(refusal(
        lazylibrarian
            .set_client_field("nzbget", "category", None)
            .await
    )
    .is_some());
}

#[tokio::test]
async fn forgetting_a_client_switches_it_off_and_clears_its_address_and_secrets() {
    let (lazylibrarian, http) = answering(vec![("cmd=writeCFG", said(DONE))]);
    assert!(lazylibrarian.forget_download_client("nzbget").await.is_ok());
    assert!(lazylibrarian.forget_download_client("0").await.is_ok());
    assert_eq!(
        sent(&http),
        [
            written("NZB_DOWNLOADER_NZBGET", "USENET", "0"),
            written("NZBGET_HOST", "NZBGet", ""),
            written("NZBGET_USER", "NZBGet", ""),
            written("NZBGET_PASS", "NZBGet", ""),
        ]
    );
}

#[tokio::test]
async fn an_unbracketed_setting_is_refused() {
    let (lazylibrarian, _) = answering(vec![(
        "cmd=readCFG",
        said("No config entry for USENET: NZB_DOWNLOADER_SABNZBD"),
    )]);
    assert!(refusal(lazylibrarian.download_clients().await).is_some());
}

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use lemonfiber_adapter_kit::testing::unborne;
use lemonfiber_contract::adapter::{about_path, ready_path, About};
use lemonfiber_fixtures::http::{Answer, Fake};
use tower::ServiceExt as _;

use super::{about, kit, DIGEST, RELEASE, UPSTREAM};
use crate::lazylibrarian::testing::{lazylibrarian_in, BASE, KEY, VERSION};

const PROFILES: &str = "/lemonfiber/books.curate/v1/profiles";

fn a_key() -> String {
    ('e'..='t').collect()
}

async fn answered_by(
    fake: &Arc<Fake>,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: &str,
) -> (StatusCode, Vec<u8>) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(key) = key {
        request = request.header(header::AUTHORIZATION, format!("Bearer {key}"));
    }
    let Ok(request) = request.body(Body::from(body.to_owned())) else {
        return (StatusCode::IM_A_TEAPOT, Vec::new());
    };
    let lazylibrarian = Arc::new(lazylibrarian_in(fake));
    let Ok(response) = kit(a_key(), lazylibrarian).router().oneshot(request).await;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();
    (status, bytes)
}

async fn answered(
    method: &str,
    path: &str,
    key: Option<&str>,
    body: &str,
) -> (StatusCode, Vec<u8>) {
    answered_by(&Fake::silent(), method, path, key, body).await
}

#[test]
fn it_speaks_both_curating_contracts_and_indexer_pull_and_names_the_release_its_recordings_were_taken_from(
) {
    let said = about();
    assert_eq!(
        said.speaks,
        [
            "indexer.pull@1.1",
            "library.curate@1.11",
            "books.curate@1.3"
        ]
    );
    assert_eq!(said.upstream, UPSTREAM);
    assert_eq!(
        said.releases
            .iter()
            .map(|release| (release.version.as_str(), release.digest.as_str()))
            .collect::<Vec<_>>(),
        [(RELEASE, DIGEST)]
    );
}

#[tokio::test]
async fn it_answers_every_operation_it_says_it_offers_and_no_other() {
    assert_eq!(
        unborne(
            &kit(a_key(), Arc::new(lazylibrarian_in(&Fake::silent()))),
            &[]
        )
        .await,
        Vec::<String>::new()
    );
}

#[tokio::test]
async fn about_is_answered_under_the_plugin_s_key() {
    let key = a_key();
    let (status, body) = answered("GET", &about_path(), Some(&key), "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(serde_json::from_slice::<About>(&body).ok(), Some(about()));
}

#[tokio::test]
async fn nothing_is_answered_without_the_key_or_under_another() {
    for key in [None, Some("not-the-plugin-s-key")] {
        assert_eq!(
            answered("POST", PROFILES, key, "{}").await.0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            answered("GET", &about_path(), key, "").await.0,
            StatusCode::UNAUTHORIZED
        );
    }
}

#[tokio::test]
async fn an_unreachable_lazylibrarian_is_answered_as_the_refusal_the_contract_declares() {
    let key = a_key();
    let (status, body) = answered("POST", PROFILES, Some(&key), "{}").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let refusal: Option<serde_json::Value> = serde_json::from_slice(&body).ok();
    assert_eq!(
        refusal.and_then(|refusal| refusal.get("type").cloned()),
        Some(serde_json::json!("unavailable"))
    );
}

#[tokio::test]
async fn an_operation_of_either_contract_is_answered_from_what_lazylibrarian_says() {
    let key = a_key();
    let fake = Fake::always(Answer::reply(200, VERSION));
    let (status, body) = answered_by(
        &fake,
        "POST",
        "/lemonfiber/library.curate/v1/identity",
        Some(&key),
        "{}",
    )
    .await;
    let said: Option<serde_json::Value> = serde_json::from_slice(&body).ok();
    assert_eq!(
        (status, said.and_then(|said| said.get("version").cloned())),
        (StatusCode::OK, Some(serde_json::json!("a0144759")))
    );
    let folder = Fake::always(Answer::reply(200, "[/data/media/books]"));
    let (status, _) = answered_by(&folder, "POST", PROFILES, Some(&key), "{}").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_capability_it_does_not_speak_is_refused_as_unknown() {
    let key = a_key();
    let (status, _) = answered(
        "POST",
        "/lemonfiber/download.usenet/v1/transfers",
        Some(&key),
        "{}",
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn it_is_ready_while_lazylibrarian_answers_its_api() {
    let key = a_key();
    let up = Fake::always(Answer::reply(200, VERSION));
    let (status, body) = answered_by(&up, "GET", &ready_path(), Some(&key), "").await;
    assert_eq!(
        (status, body.as_slice()),
        (StatusCode::OK, b"true".as_slice())
    );
    assert!(up
        .requests()
        .iter()
        .all(|asked| asked.url == format!("{BASE}/api?cmd=getCurrentVersion&apikey={KEY}")));
    for down in [Fake::silent(), Fake::always(Answer::reply(503, ""))] {
        let (status, body) = answered_by(&down, "GET", &ready_path(), Some(&key), "").await;
        assert_eq!(
            (status, body.as_slice()),
            (StatusCode::OK, b"false".as_slice())
        );
    }
}

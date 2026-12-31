use std::sync::Arc;

use lemonfiber_adapter_kit::credential::Holding;
use lemonfiber_contract::wire::UNREPEATED;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::service::Failure;

use super::testing::{
    answering, lazylibrarian_in, refusal, said, sent, BASE, KEY, KEY_REFUSED, VERSION,
};
use super::{unsupported, LazyLibrarian, SERVICE};

struct Unheld;

impl Holding for Unheld {
    fn key(&self) -> Result<String, String> {
        Err("no key was written".to_owned())
    }
}

#[tokio::test]
async fn it_answers_while_its_api_names_a_version_to_the_key_it_holds() {
    let (lazylibrarian, http) = answering(vec![("cmd=getCurrentVersion", said(VERSION))]);
    assert!(lazylibrarian.answers().await);
    assert_eq!(
        sent(&http),
        [format!("/api?cmd=getCurrentVersion&apikey={KEY}")]
    );
}

#[tokio::test]
async fn it_does_not_answer_where_nothing_does_or_its_key_is_refused() {
    for http in [Fake::silent(), Fake::always(said(KEY_REFUSED))] {
        assert!(!lazylibrarian_in(&http).answers().await);
    }
}

#[tokio::test]
async fn a_refused_key_is_unauthorised_and_any_other_refusal_says_lazylibrarian_s_words() {
    for body in [
        KEY_REFUSED,
        r#"{"Success": false, "Data": "", "Error": {"Code": 503, "Message": "Invalid API key"}}"#,
    ] {
        let (lazylibrarian, _) = answering(vec![("cmd=", said(body))]);
        assert!(matches!(
            lazylibrarian.version().await,
            Err(Failure::Unauthorised { .. })
        ));
    }
    let (lazylibrarian, _) = answering(vec![(
        "cmd=",
        said(
            r#"{"Success": false, "Data": "", "Error": {"Code": 501, "Message": "Unknown command"}}"#,
        ),
    )]);
    assert_eq!(
        refusal(lazylibrarian.version().await),
        Some("LazyLibrarian did not do what it was asked: Unknown command".to_owned())
    );
    let (lazylibrarian, _) = answering(vec![("cmd=", said(r#"{"Success": false}"#))]);
    assert_eq!(
        refusal(lazylibrarian.version().await),
        Some(format!(
            "LazyLibrarian did not do what it was asked: {UNREPEATED}"
        ))
    );
}

#[tokio::test]
async fn a_version_it_does_not_name_is_refused() {
    for body in [
        r#"{"Success": true, "Data": ""}"#,
        r#"{"Success": true, "Data": 7}"#,
    ] {
        let (lazylibrarian, _) = answering(vec![("cmd=", said(body))]);
        assert_eq!(
            refusal(lazylibrarian.version().await),
            Some("LazyLibrarian named no version".to_owned())
        );
    }
}

#[tokio::test]
async fn a_status_other_than_a_success_is_the_refusal_it_amounts_to() {
    let (lazylibrarian, _) = answering(vec![("cmd=", Answer::reply(503, ""))]);
    assert!(matches!(
        lazylibrarian.version().await,
        Err(Failure::Unavailable { .. })
    ));
}

#[tokio::test]
async fn nothing_is_asked_without_a_key() {
    let http = Fake::silent();
    let lazylibrarian = LazyLibrarian::new(http.clone(), BASE, Arc::new(Unheld));
    assert_eq!(
        refusal(lazylibrarian.version().await),
        Some("this adapter could not read its key for LazyLibrarian in upstream.json".to_owned())
    );
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_command_carried_out_is_answered_ok_and_anything_else_is_refused_in_its_words() {
    let (lazylibrarian, http) = answering(vec![
        ("cmd=queueBook", said("OK\n")),
        ("cmd=unqueueBook", said("Invalid id: X")),
    ]);
    assert!(lazylibrarian
        .done("queueBook", &[("id", "a b")])
        .await
        .is_ok());
    assert_eq!(
        refusal(lazylibrarian.done("unqueueBook", &[("id", "X")]).await),
        Some("Invalid id: X".to_owned())
    );
    assert_eq!(
        sent(&http).first().map(String::as_str),
        Some(format!("/api?cmd=queueBook&id=a+b&apikey={KEY}").as_str())
    );
    assert_eq!(
        refusal(lazylibrarian.done("queueBook", &[("id", "b")]).await),
        None
    );
}

#[test]
fn what_it_cannot_do_is_unsupported_and_blamed_on_it() {
    assert!(matches!(
        unsupported("no such thing"),
        Failure::Unsupported { service, detail, .. } if service == SERVICE && detail == "no such thing"
    ));
}

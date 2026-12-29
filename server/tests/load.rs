mod common;

use std::time::Duration;

use axum::body::Body;
use axum::http::StatusCode;
use axum::response::Response;
use cashcalibur::app::App;
use cashcalibur::load::Limits;
use common::{Client, FORM};
use futures_util::{StreamExt, stream};
use http_body_util::BodyExt;
use jiff::civil::date;
use serde_json::{Value, json};
use tokio::time::timeout;

const BUSY: (StatusCode, &str) = (StatusCode::SERVICE_UNAVAILABLE, "busy");

/// A server with little room, its owner and somebody invited.
async fn cramped(limits: Limits) -> (Client, Client) {
    let limits = Limits { patience: Duration::from_millis(200), ..limits };
    let app = App::in_memory(|| date(2026, 12, 22)).unwrap().holding(limits);
    let owner = Client::of(app, None).begun().await.locked("ein langes Wort").await;
    let kim = owner.invites("Kim", &["Giro"]).await;
    (owner, kim)
}

async fn said(answer: Response) -> (StatusCode, String) {
    let status = answer.status();
    let body = timeout(Duration::from_secs(5), answer.into_body().collect()).await.expect("an answer without an end");
    let body: Value = serde_json::from_slice(&body.unwrap().to_bytes()).unwrap();
    (status, body["error"].as_str().unwrap_or_default().to_owned())
}

/// Asks for something without reading the answer.
async fn asks(client: &Client, path: &str) -> Response {
    client.answer("GET", path, &[], Body::empty()).await
}

fn is_busy((status, code): (StatusCode, String)) -> bool {
    (status, code.as_str()) == BUSY
}

/// A body of which most never arrives.
fn unfinished() -> Body {
    Body::from_stream(stream::iter([Ok::<_, std::io::Error>("{")]).chain(stream::pending()))
}

#[tokio::test]
async fn answers_nobody_reads_only_hold_up_whoever_asked() {
    let (owner, kim) = cramped(Limits { bytes: 1000, ..Limits::default() }).await;
    let unread = asks(&kim, "/state").await;
    assert_eq!(unread.status(), StatusCode::OK);
    assert!(is_busy(said(asks(&kim, "/state").await).await));
    assert_eq!(asks(&owner, "/state").await.status(), StatusCode::OK);
    drop(unread);
    assert_eq!(asks(&kim, "/state").await.status(), StatusCode::OK);
}

#[tokio::test]
async fn an_answer_waits_until_the_one_before_is_read() {
    let (_, kim) = cramped(Limits { bytes: 1000, ..Limits::default() }).await;
    let unread = asks(&kim, "/state").await;
    let read = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        unread.into_body().collect().await.unwrap().to_bytes().len()
    };
    let (next, length) = tokio::join!(asks(&kim, "/state"), read);
    assert!(length > 1000);
    assert_eq!(next.status(), StatusCode::OK);
}

#[tokio::test]
async fn unfinished_uploads_only_hold_up_whoever_sends_them() {
    let (owner, kim) = cramped(Limits { bytes: 30 << 20, ..Limits::default() }).await;
    let upload = |client: &Client| {
        let client = client.copy();
        let large = (20 << 20).to_string();
        async move {
            let head = [("content-length", large.as_str())];
            timeout(Duration::from_secs(2), client.answer("POST", "/import/look", &head, unfinished())).await
        }
    };
    let first = tokio::spawn(upload(&kim));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(is_busy(said(upload(&kim).await.expect("the second one waits")).await));
    assert!(upload(&owner).await.is_err(), "it goes on with what arrives");
    assert!(first.await.unwrap().is_err());
    assert_eq!(asks(&kim, "/state").await.status(), StatusCode::OK);
}

#[tokio::test]
async fn invited_people_together_leave_the_owner_a_share() {
    let (owner, kim) = cramped(Limits { bytes: 1000, ..Limits::default() }).await;
    let (ada, ben) = (owner.invites("Ada", &[]).await, owner.invites("Ben", &[]).await);
    let (_first, _second) = (asks(&kim, "/state").await, asks(&ada, "/state").await);
    assert!(is_busy(said(asks(&ben, "/state").await).await));
    assert_eq!(asks(&owner, "/state").await.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_person_has_only_so_many_requests_at_once() {
    let (owner, kim) = cramped(Limits { requests: 2, ..Limits::default() }).await;
    let first = kim.news().await;
    let _second = kim.news().await;
    assert!(is_busy(said(asks(&kim, "/events").await).await));
    assert_eq!(asks(&owner, "/events").await.status(), StatusCode::OK);
    drop(first);
    kim.news().await;
}

#[tokio::test]
async fn a_backup_on_its_way_in_leaves_room_for_the_rest() {
    let (owner, _) = cramped(Limits { bytes: 1000, ..Limits::default() }).await;
    let upload = owner.copy();
    let upload = tokio::spawn(async move {
        let head = [("content-type", FORM), ("content-length", "5000000000")];
        upload.answer("POST", "/backups/restore", &head, unfinished()).await.status()
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(asks(&owner, "/state").await.status(), StatusCode::OK);
    assert!(!upload.is_finished());
}

#[tokio::test]
async fn strangers_only_send_small_bodies() {
    let client = Client::new().await;
    let long = "a".repeat(100 << 10);
    for (path, body) in [("/invitation/look", json!({ "code": long })), ("/invitation", json!({ "code": long, "password": "ein langes Wort" }))] {
        assert_eq!(client.raw("POST", path, body.to_string().into()).await.0, StatusCode::PAYLOAD_TOO_LARGE, "{path}");
    }
}

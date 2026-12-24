mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::Client;
use serde_json::{Value, json};
use tower::ServiceExt;

#[tokio::test]
async fn a_device_only_gets_what_changed_since_it_last_asked() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Kiosk;-2,00", "02.12.2026;Kino am Ring;-23,00"]).await;
    let all = c.state().await;
    assert_eq!((all["full"].as_bool(), all["bookings"].as_array().unwrap().len()), (Some(true), 2));

    let kino = c.booking("Kino am Ring").await["id"].clone();
    let answer = c.ok("POST", "/do", json!({ "since": all["rev"], "command": { "do": "patchBooking", "id": kino, "note": "mit Mara" } })).await;
    let news = &answer["state"];
    assert_eq!(news["full"], false);
    assert_eq!(news["bookings"].as_array().unwrap().len(), 1);
    assert_eq!(news["bookings"][0]["note"], "mit Mara");

    c.act(json!({ "do": "deleteAccount", "id": c.account("Giro").await["id"] })).await;
    let later = c.ok("GET", &format!("/state?since={}", news["rev"]), Value::Null).await;
    assert_eq!((later["bookings"].as_array().unwrap().len(), later["gone"].as_array().unwrap().len()), (0, 2));
}

#[tokio::test]
async fn a_renamed_category_reaches_the_bookings_on_other_devices() {
    let c = Client::new().await;
    c.import("Giro", &["02.12.2026;Kino am Ring;-23,00"]).await;
    let rev = c.state().await["rev"].clone();
    c.act(json!({ "do": "putCategory", "was": "Freizeit", "category": { "name": "Ausgehen", "hue": 2, "subs": [{ "name": "Filme", "was": "Kino" }] } })).await;
    let news = c.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!((&news["bookings"][0]["category"], &news["bookings"][0]["sub"]), (&json!("Ausgehen"), &json!("Filme")));
}

#[tokio::test]
async fn a_failed_command_changes_nothing() {
    let c = Client::new().await;
    let before = c.state().await["rev"].clone();
    assert_eq!(c.refused(json!({ "do": "addBooking", "account": "77", "name": "Kiosk", "amount": -200 })).await, "not_found");
    assert_eq!(c.state().await["rev"], before);
    let (status, _) = c.send("POST", "/do", json!({ "since": 0, "command": { "do": "fly" } })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn preferences_belong_to_the_person_and_keep_what_was_not_mentioned() {
    let c = Client::new().await;
    c.act(json!({ "do": "prefs", "patch": { "hide": true, "cards": ["ziele"] } })).await;
    c.act(json!({ "do": "prefs", "patch": { "hide": false } })).await;
    let prefs = c.state().await["prefs"].clone();
    assert_eq!((&prefs["hide"], &prefs["cards"]), (&json!(false), &json!(["ziele"])));
}

#[tokio::test]
async fn a_proxy_is_told_to_pass_news_on_at_once() {
    let c = Client::new().await;
    let asked = Request::get("/api/events").body(Body::empty()).unwrap();
    let answer = c.app.router().oneshot(asked).await.unwrap();
    assert_eq!(answer.headers()["x-accel-buffering"], "no");
}

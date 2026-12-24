mod common;

use axum::http::StatusCode;
use common::Client;
use serde_json::{Value, json};

#[tokio::test]
async fn without_a_password_the_app_is_open_and_with_one_it_asks() {
    let c = Client::new().await;
    assert_eq!(c.ok("GET", "/session", Value::Null).await, json!({ "fresh": false, "locked": false, "signedIn": true }));
    let token = c.ok("PUT", "/password", json!({ "current": "", "next": "correct horse" })).await["token"].as_str().unwrap().to_owned();
    assert_eq!(c.ok("GET", "/session", Value::Null).await, json!({ "fresh": false, "locked": true, "signedIn": false }));
    assert_eq!(c.send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(c.send("POST", "/session", json!({ "password": "wrong horse" })).await.1, json!({ "error": "wrong_password" }));

    let own = c.device(&token);
    own.state().await;
    assert_eq!(own.send("PUT", "/password", json!({ "current": "nope", "next": "" })).await.1, json!({ "error": "wrong_password" }));
    own.ok("DELETE", "/session", Value::Null).await;
    assert_eq!(own.send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);

    let again = c.ok("POST", "/session", json!({ "password": "correct horse" })).await["token"].as_str().unwrap().to_owned();
    c.device(&again).ok("PUT", "/password", json!({ "current": "correct horse", "next": "" })).await;
    c.state().await;
}

#[tokio::test]
async fn a_new_password_signs_other_devices_out() {
    let c = Client::new().await;
    let first = c.ok("PUT", "/password", json!({ "current": "", "next": "correct horse" })).await["token"].as_str().unwrap().to_owned();
    let second = c.ok("POST", "/session", json!({ "password": "correct horse" })).await["token"].as_str().unwrap().to_owned();
    c.device(&second).ok("PUT", "/password", json!({ "current": "correct horse", "next": "battery staple" })).await;
    c.device(&second).state().await;
    assert_eq!(c.device(&first).send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);
}

async fn couple() -> (Client, Client) {
    let c = Client::new().await;
    c.act(json!({ "do": "addAccount", "name": "Geheim", "balance": 50000 })).await;
    c.import("Giro", &["01.12.2026;Kino am Ring;-10,00"]).await;
    c.import("Geheim", &["02.12.2026;Juwelier Gold;-300,00"]).await;
    c.act(json!({ "do": "putRule", "words": ["Juwelier"], "place": { "category": "Freizeit" }, "old": false })).await;
    let token = c.ok("PUT", "/password", json!({ "current": "", "next": "correct horse" })).await["token"].as_str().unwrap().to_owned();
    let owner = c.device(&token);
    let link = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [owner.account("Giro").await["id"]] })).await;
    let accepted = c.ok("POST", "/invitation", json!({ "code": link, "password": "mara mag meer" })).await;
    assert_eq!(c.send("POST", "/invitation", json!({ "code": link, "password": "zweites mal" })).await.1, json!({ "error": "invitation_gone" }));
    let mara = c.device(accepted["token"].as_str().unwrap());
    (owner, mara)
}

#[tokio::test]
async fn the_second_person_sees_only_the_accounts_picked_for_them() {
    let (owner, mara) = couple().await;
    let state = mara.state().await;
    let text = state.to_string();
    assert!(text.contains("Kino am Ring") && !text.contains("Juwelier") && !text.contains("Geheim"), "{text}");
    assert_eq!(state["worth"], json!([]));
    assert_eq!(state["person"], json!({ "name": "Mara", "owner": false }));

    let hidden = owner.booking("Juwelier Gold").await["id"].clone();
    assert_eq!(mara.refused(json!({ "do": "patchBooking", "id": hidden, "note": "?" })).await, "not_found");
    assert_eq!(mara.refused(json!({ "do": "deleteAccount", "id": owner.account("Giro").await["id"] })).await, "owner_only");
    let (_, table) = mara.raw("GET", "/export.csv", vec![]).await;
    assert!(!String::from_utf8(table).unwrap().contains("uwelier"));
}

#[tokio::test]
async fn an_account_added_to_the_shared_ones_brings_its_past_along() {
    let (owner, mara) = couple().await;
    let rev = mara.state().await["rev"].clone();
    let ids = [owner.account("Giro").await["id"].clone(), owner.account("Geheim").await["id"].clone()];
    owner.act(json!({ "do": "sees", "sees": ids })).await;
    let news = mara.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!((&news["full"], news["bookings"].as_array().unwrap().len()), (&json!(true), 2));
}

#[tokio::test]
async fn a_person_taken_out_has_no_access_any_more() {
    let (owner, mara) = couple().await;
    assert_eq!(owner.state().await["partner"]["name"], "Mara");
    owner.act(json!({ "do": "dropPartner" })).await;
    assert_eq!(mara.send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(owner.send("POST", "/session", json!({ "password": "mara mag meer" })).await.1, json!({ "error": "wrong_password" }));
}

#[tokio::test]
async fn nobody_is_invited_into_an_app_without_a_password() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    assert_eq!(c.refused(json!({ "do": "invite", "name": "Mara", "sees": [giro] })).await, "password_first");
}

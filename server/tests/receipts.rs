mod common;

use axum::http::StatusCode;
use common::Client;
use serde_json::{Value, json};

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";
const PAPER: &[u8] = b"%PDF-1.7 a paper";

async fn put(client: &Client, id: &str, file: &[u8]) -> (StatusCode, Value) {
    let (status, answer) = client.raw("PUT", &format!("/bookings/{id}/receipt"), file.to_vec()).await;
    (status, serde_json::from_slice(&answer).unwrap())
}

async fn bought(client: &Client, name: &str) -> String {
    let account = client.account("Giro").await["id"].clone();
    client.act(json!({ "do": "addBooking", "account": account, "name": name, "amount": -1200 })).await.as_str().unwrap().to_owned()
}

fn files(client: &Client) -> usize {
    std::fs::read_dir(client.folder.as_ref().unwrap().path().join("receipts")).unwrap().count()
}

#[tokio::test]
async fn a_receipt_comes_back_as_it_was_and_cannot_run_as_a_page() {
    let client = Client::on_disk().begun().await;
    let id = bought(&client, "Bäcker").await;
    assert_eq!(client.booking("Bäcker").await["receipt"], Value::Null);

    let (status, answer) = put(&client, &id, PHOTO).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["state"]["bookings"][0]["receipt"], true);
    let (status, head, bytes) = client.full("GET", &format!("/bookings/{id}/receipt"), "", vec![]).await;
    assert_eq!((status, bytes.as_slice()), (StatusCode::OK, PHOTO));
    assert_eq!(head["content-type"], "image/jpeg");
    assert_eq!(head["x-content-type-options"], "nosniff");
    assert_eq!(head["content-security-policy"], "default-src 'none'; sandbox");
    assert!(head["cache-control"].to_str().unwrap().contains("private"));

    put(&client, &id, PAPER).await;
    let (_, head, bytes) = client.full("GET", &format!("/bookings/{id}/receipt"), "", vec![]).await;
    assert_eq!((head["content-type"].to_str().unwrap(), bytes.as_slice()), ("application/pdf", PAPER));
    assert_eq!(files(&client), 1);
}

#[tokio::test]
async fn only_photos_and_pdfs_of_a_sane_size_are_taken() {
    let client = Client::on_disk().begun().await;
    let id = bought(&client, "Bäcker").await;
    for file in [&b"<svg onload=alert(1)>"[..], b"<!doctype html>", b"", b"MZ"] {
        assert_eq!(put(&client, &id, file).await, (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": "receipt_unknown" })));
    }
    let large = [PHOTO, &vec![0; 16 << 20]].concat();
    assert_eq!(put(&client, &id, &large).await.1["error"], "file_too_large");
}

#[tokio::test]
async fn a_receipt_goes_with_its_booking() {
    let client = Client::on_disk().begun().await;
    let (first, second) = (bought(&client, "Bäcker").await, bought(&client, "Kino").await);
    put(&client, &first, PHOTO).await;
    put(&client, &second, PHOTO).await;
    assert_eq!(files(&client), 2);

    client.ok("DELETE", &format!("/bookings/{first}/receipt"), Value::Null).await;
    assert_eq!(client.booking("Bäcker").await["receipt"], Value::Null);
    assert_eq!(client.raw("GET", &format!("/bookings/{first}/receipt"), vec![]).await.0, StatusCode::NOT_FOUND);
    client.act(json!({ "do": "deleteBooking", "id": second })).await;
    assert_eq!(files(&client), 2, "both can still come back");

    client.later();
    client.act(json!({ "do": "deleteBooking", "id": first })).await;
    assert_eq!(files(&client), 0);
}

#[tokio::test]
async fn a_receipt_on_a_part_stays_when_the_booking_is_whole_again() {
    let client = Client::on_disk().begun().await;
    let id = bought(&client, "Markt").await;
    client.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Freizeit", "amount": 200 }] })).await;
    let part = client.bookings().await.iter().find(|b| b["amount"] == -200).unwrap()["id"].as_str().unwrap().to_owned();
    put(&client, &part, PHOTO).await;
    client.act(json!({ "do": "join", "id": id })).await;
    assert_eq!(client.raw("GET", &format!("/bookings/{id}/receipt"), vec![]).await.1, PHOTO);
}

#[tokio::test]
async fn only_who_sees_the_account_sees_the_receipt() {
    let open = Client::on_disk().begun().await;
    let id = bought(&open, "Geschenk").await;
    put(&open, &id, PHOTO).await;
    let client = open.locked("ein langes Wort").await;
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await["code"].clone();
    let partner = client.accept(&code, "ein anderes Wort").await;

    let path = format!("/bookings/{id}/receipt");
    assert_eq!(client.guest().raw("GET", &path, vec![]).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(partner.raw("GET", &path, vec![]).await.0, StatusCode::NOT_FOUND);
    assert_eq!(partner.raw("DELETE", &path, vec![]).await.0, StatusCode::NOT_FOUND);
    assert_eq!(put(&partner, &id, PAPER).await.0, StatusCode::NOT_FOUND);
    assert_eq!(files(&client), 1);

    client.share("Giro", &[&partner]).await;
    assert_eq!(partner.raw("GET", &path, vec![]).await, (StatusCode::OK, PHOTO.to_vec()));
}

#[tokio::test]
async fn a_guarantee_needs_a_receipt_and_goes_with_it() {
    let client = Client::on_disk().begun().await;
    let id = bought(&client, "Kaffeemaschine").await;
    let until = |day: Value| json!({ "do": "patchBooking", "id": id, "guarantee": day });
    assert_eq!(client.refused(until(json!("2028-12-20"))).await, "receipt_missing");

    put(&client, &id, PHOTO).await;
    client.act(until(json!("2028-12-20"))).await;
    client.act(json!({ "do": "patchBooking", "id": id, "note": "Küche" })).await;
    put(&client, &id, PAPER).await;
    assert_eq!(client.booking("Kaffeemaschine").await["guarantee"], "2028-12-20", "a better picture changes nothing about it");

    client.act(until(Value::Null)).await;
    assert_eq!(client.booking("Kaffeemaschine").await["guarantee"], Value::Null);
    client.act(until(json!("2028-12-20"))).await;
    let gone = client.ok("DELETE", &format!("/bookings/{id}/receipt"), Value::Null).await;
    assert_eq!(client.booking("Kaffeemaschine").await["guarantee"], Value::Null);
    client.act(json!({ "do": "undo", "id": gone["undo"] })).await;
    assert_eq!(client.booking("Kaffeemaschine").await["guarantee"], "2028-12-20");
}

#[tokio::test]
async fn a_guarantee_moves_along_with_the_receipt_of_a_part() {
    let client = Client::on_disk().begun().await;
    let id = bought(&client, "Markt").await;
    client.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Freizeit", "amount": 200 }] })).await;
    let part = client.bookings().await.iter().find(|b| b["amount"] == -200).unwrap()["id"].as_str().unwrap().to_owned();
    put(&client, &part, PHOTO).await;
    client.act(json!({ "do": "patchBooking", "id": part, "guarantee": "2028-12-20" })).await;
    client.act(json!({ "do": "join", "id": id })).await;
    assert_eq!(client.booking("Markt").await["guarantee"], "2028-12-20");
}

#[tokio::test]
async fn nobody_sets_a_guarantee_on_what_they_do_not_see() {
    let open = Client::on_disk().begun().await;
    let id = bought(&open, "Geschenk").await;
    put(&open, &id, PHOTO).await;
    let owner = open.locked("ein langes Wort").await;
    let partner = owner.invites("Kim", &[]).await;
    assert_eq!(partner.refused(json!({ "do": "patchBooking", "id": id, "guarantee": "2028-12-20" })).await, "not_found");
    assert_eq!(owner.booking("Geschenk").await["guarantee"], Value::Null);
}

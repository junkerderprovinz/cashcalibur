mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::http::StatusCode;
use cashcalibur::app::App;
use cashcalibur::disk::Space;
use common::Client;
use jiff::civil::date;
use serde_json::{Value, json};
use tempfile::TempDir;

const MB: u64 = 1 << 20;
const PASSWORD: &str = "ein langes Wort";

/// A disk that is as full as the test says.
struct Disk {
    owner: Client,
    kim: Client,
    free: Arc<AtomicU64>,
}

impl Disk {
    async fn new() -> Disk {
        let folder = Arc::new(TempDir::new().unwrap());
        let free = Arc::new(AtomicU64::new(1000 * MB));
        let left = free.clone();
        let app = App::open(folder.path(), || date(2026, 12, 22)).unwrap();
        let app = app.on_a_disk(move || Space { free: left.load(Ordering::Relaxed), whole: 4000 * MB });
        let owner = Client::of(app, Some(folder)).begun().await.locked(PASSWORD).await;
        let kim = owner.invites("Kim", &["Giro"]).await;
        Disk { owner, kim, free }
    }

    fn has(&self, megabytes: u64) {
        self.free.store(megabytes * MB, Ordering::Relaxed);
    }
}

async fn buy(client: &Client, name: &str) -> String {
    let account = client.account("Giro").await["id"].clone();
    client.act(json!({ "do": "addBooking", "account": account, "name": name, "amount": -1200 })).await.as_str().unwrap().to_owned()
}

/// The code a receipt is turned down with, or nothing.
async fn receipt(client: &Client, id: &str) -> String {
    let photo = [&b"\xff\xd8\xff\xe0"[..], &[0; 5000]].concat();
    let (_, answer) = client.raw("PUT", &format!("/bookings/{id}/receipt"), photo).await;
    serde_json::from_slice::<Value>(&answer).unwrap()["error"].as_str().unwrap_or_default().to_owned()
}

/// Reads a statement of so many bookings.
async fn statement(client: &Client, bookings: usize) -> (StatusCode, Value) {
    let id = client.account("Giro").await["id"].as_str().unwrap().to_owned();
    let lines: String = (0..bookings).map(|n| format!("2{}.12.2026;Laden {n} in der Hauptstraße;-{n},50\n", n % 3)).collect();
    let (status, answer) = client.raw("POST", &format!("/import?account={id}"), format!("Datum;Name;Betrag\n{lines}").into()).await;
    (status, serde_json::from_slice(&answer).unwrap())
}

#[tokio::test]
async fn receipts_stop_before_the_disk_is_full_and_the_owner_comes_last() {
    let disk = Disk::new().await;
    let id = buy(&disk.owner, "Kino").await;
    disk.has(300);
    assert_eq!(receipt(&disk.kim, &id).await, "disk_full");
    assert_eq!(receipt(&disk.owner, &id).await, "");
    disk.has(200);
    assert_eq!(receipt(&disk.owner, &id).await, "disk_full");
    let folder = disk.owner.folder.as_ref().unwrap().path().join("receipts");
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
}

#[tokio::test]
async fn a_change_that_needs_much_room_is_turned_down_whole() {
    let disk = Disk::new().await;
    disk.has(200);
    let (status, answer) = statement(&disk.owner, 1500).await;
    assert_eq!((status, &answer["error"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!("disk_full")));
    assert!(disk.owner.bookings().await.is_empty());
    disk.has(1000);
    assert_eq!(statement(&disk.owner, 1500).await.0, StatusCode::OK);
}

#[tokio::test]
async fn everyday_changes_go_on_when_the_disk_is_nearly_full() {
    let disk = Disk::new().await;
    disk.has(20);
    let mut ids = vec![];
    for n in 0..60 {
        ids.push(buy(&disk.owner, &format!("Laden {n}")).await);
    }
    for id in ids {
        disk.owner.act(json!({ "do": "deleteBooking", "id": id })).await;
    }
    assert!(disk.owner.sign_in(PASSWORD).await.is_in().await);
}

#[tokio::test]
async fn invited_people_can_delete_but_not_take_the_last_of_the_disk() {
    let disk = Disk::new().await;
    let id = buy(&disk.kim, "Kino").await;
    disk.has(20);
    disk.kim.act(json!({ "do": "deleteBooking", "id": id })).await;
    let account = disk.kim.account("Giro").await["id"].clone();
    let mut said = String::new();
    for n in 0..500 {
        let new = json!({ "do": "addBooking", "account": account, "name": format!("Laden {n}"), "amount": -1, "note": "n".repeat(900) });
        let (_, answer) = disk.kim.send("POST", "/do", json!({ "since": 0, "command": new })).await;
        if let Some(code) = answer["error"].as_str() {
            said = code.to_owned();
            break;
        }
    }
    assert_eq!(said, "disk_full");
}

#[tokio::test]
async fn a_backup_that_leaves_no_room_is_not_kept() {
    let disk = Disk::new().await;
    disk.has(200);
    disk.owner.ok("POST", "/backups", Value::Null).await;
    disk.has(100);
    let (_, answer) = disk.owner.send("POST", "/backups", Value::Null).await;
    assert_eq!(answer["error"], "disk_full");
    assert_eq!(disk.owner.ok("GET", "/backups", Value::Null).await["list"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_backup_is_not_begun_where_one_like_the_last_does_not_fit() {
    let disk = Disk::new().await;
    disk.owner.ok("POST", "/backups", Value::Null).await;
    disk.has(128);
    let (_, answer) = disk.owner.send("POST", "/backups", Value::Null).await;
    assert_eq!(answer["error"], "disk_full");
}

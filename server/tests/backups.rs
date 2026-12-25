mod common;

use std::path::PathBuf;
use std::sync::Arc;

use axum::http::StatusCode;
use coinrealm::clockwork;
use common::{Client, FORM, form, named, totp};
use jiff::civil::{DateTime, datetime};
use serde_json::{Value, json};

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";
const WORD: &str = "ein langes Wort";

fn receipts(client: &Client) -> usize {
    std::fs::read_dir(client.folder.as_ref().unwrap().path().join("receipts")).map_or(0, |d| d.count())
}

fn folder(client: &Client) -> PathBuf {
    client.folder.as_ref().unwrap().path().to_owned()
}

/// A server with an account, a booking and its receipt.
async fn household() -> Client {
    let client = Client::on_disk().begun().await;
    let account = client.account("Giro").await["id"].clone();
    let id = client.act(json!({ "do": "addBooking", "account": account, "name": "Kamera", "amount": -30000 })).await;
    let (status, _) = client.raw("PUT", &format!("/bookings/{}/receipt", id.as_str().unwrap()), PHOTO.to_vec()).await;
    assert_eq!(status, StatusCode::OK);
    client
}

async fn copy(client: &Client) -> Vec<u8> {
    let (status, bytes) = client.raw("GET", "/backup", vec![]).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&bytes));
    bytes
}

async fn restore(client: &Client, password: &str, file: &[u8]) -> (StatusCode, Value) {
    let fields: &[(&str, &str)] = if password.is_empty() { &[] } else { &[("password", password)] };
    client.upload("/backups/restore", fields, file).await
}

async fn turned_down(client: &Client, password: &str, file: &[u8]) -> String {
    let (status, answer) = restore(client, password, file).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    answer["error"].as_str().unwrap().to_owned()
}

fn has(bytes: &[u8], text: &[u8]) -> bool {
    bytes.windows(text.len()).any(|w| w == text)
}

#[tokio::test]
async fn a_backup_brings_everything_back() {
    let client = household().await;
    let file = copy(&client).await;
    let before = client.state().await;
    let known = before["rev"].as_i64().unwrap();

    let id = client.booking("Kamera").await["id"].clone();
    client.act(json!({ "do": "deleteBooking", "id": id })).await;
    client.act(json!({ "do": "addAccount", "name": "Später" })).await;
    assert_eq!(receipts(&client), 0);

    assert_eq!(restore(&client, "", &file).await, (StatusCode::OK, json!({})));
    let after = client.ok("GET", &format!("/state?since={known}"), Value::Null).await;
    assert_eq!(after["full"], true);
    assert!(after["rev"].as_i64().unwrap() > known);
    assert_eq!((&after["bookings"], &after["accounts"]), (&before["bookings"], &before["accounts"]));
    let path = format!("/bookings/{}/receipt", id.as_str().unwrap());
    assert_eq!(client.raw("GET", &path, vec![]).await, (StatusCode::OK, PHOTO.to_vec()));

    client.act(json!({ "do": "addAccount", "name": "Danach" })).await;
    let folder = client.folder.clone().unwrap();
    drop(client);
    assert_eq!(Client::in_folder(folder).account("Danach").await["name"], "Danach");
}

#[tokio::test]
async fn a_backup_moves_to_another_server() {
    let client = household().await;
    client.change_password("", WORD).await;
    let file = copy(&client).await;
    assert!(file.starts_with(b"CoinRealm backup\n"));

    let other = Client::on_disk();
    assert_eq!(turned_down(&other, "", &file).await, "backup_locked");
    assert_eq!(turned_down(&other, "ein falsches Wort", &file).await, "wrong_password");
    assert_eq!(other.ok("GET", "/session", Value::Null).await["fresh"], true);

    assert_eq!(restore(&other, WORD, &file).await, (StatusCode::OK, json!({})));
    assert_eq!(other.guest().raw("GET", "/state", vec![]).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(other.booking("Kamera").await["receipt"], true);
    assert_eq!(receipts(&other), 1);
    assert!(other.app.keybox.state().recoverable, "the password that came along opens the key too");
    // The word that opened the copy also locks the next one.
    assert_eq!(restore(&client, "", &copy(&other).await).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_copy_opens_with_the_password_of_its_time() {
    let client = household().await;
    client.change_password("", WORD).await;
    let old = copy(&client).await;
    assert_eq!(restore(&client, "", &old).await, (StatusCode::OK, json!({})));

    client.change_password(WORD, "ein neues Wort").await;
    assert_eq!(turned_down(&client, "", &old).await, "backup_locked");
    assert_eq!(turned_down(&client, "ein neues Wort", &old).await, "wrong_password");
    assert_eq!(restore(&client, WORD, &old).await.0, StatusCode::OK);
    // Restoring an old copy leaves the password as it is.
    client.sign_in("ein neues Wort").await;
    assert_eq!(restore(&client, "", &copy(&client).await).await.0, StatusCode::OK);

    client.remove_password("ein neues Wort").await;
    assert_eq!(restore(&client, "", &copy(&client).await).await.0, StatusCode::OK);
}

#[tokio::test]
async fn damaged_files_change_nothing() {
    let client = household().await;
    let open = copy(&client).await;
    client.change_password("", WORD).await;
    let sealed = copy(&client).await;
    let before = client.state().await;

    assert_eq!(turned_down(&client, "", b"PK\x03\x04 something else").await, "backup_unknown");
    assert_eq!(turned_down(&client, "", b"").await, "backup_unknown");
    for whole in [&open, &sealed] {
        assert_eq!(turned_down(&client, "", &whole[..whole.len() - 1]).await, "backup_broken");
        assert_eq!(turned_down(&client, "", &whole[..60]).await, "backup_broken");
        let mut turned = whole.clone();
        let middle = turned.len() - 40;
        turned[middle] ^= 1;
        assert_eq!(turned_down(&client, "", &turned).await, "backup_broken");
    }
    let mut newer = open.clone();
    let at = newer.windows(9).position(|w| w == b"\"format\":").unwrap() + 9;
    newer[at] = b'9';
    assert_eq!(turned_down(&client, "", &newer).await, "backup_newer");

    assert_eq!(client.state().await, before);
    assert_eq!(receipts(&client), 1);
    assert!(std::fs::read_dir(folder(&client)).unwrap().all(|f| !f.unwrap().file_name().to_str().unwrap().starts_with("staging")));
}

#[tokio::test]
async fn bank_access_goes_along_only_when_asked_for_and_locked() {
    let client = household().await;
    client.act(json!({ "do": "ki", "patch": { "on": true, "key": "sk-very-secret" } })).await;
    assert_eq!(client.refused(json!({ "do": "backups", "patch": { "carry": true } })).await, "password_first");
    let file = copy(&client).await;

    let other = Client::on_disk();
    restore(&other, "", &file).await;
    assert_eq!(other.state().await["ki"]["hasKey"], false);
    // A copy without access leaves the access that is there.
    restore(&client, "", &file).await;
    assert_eq!(client.state().await["ki"]["hasKey"], true);

    client.change_password("", WORD).await;
    client.act(json!({ "do": "backups", "patch": { "carry": true } })).await;
    let file = copy(&client).await;
    let other = Client::on_disk();
    restore(&other, WORD, &file).await;
    assert_eq!(other.state().await["ki"]["hasKey"], true);

    client.remove_password(WORD).await;
    assert_eq!(client.state().await["backups"]["carry"], false);
}

#[tokio::test]
async fn a_bank_without_its_access_says_so_but_an_address_needs_none() {
    let client = household().await;
    client.app.db().execute_batch("INSERT INTO bank (name, way, access) VALUES ('Bitcoin', 'address', x'00'), ('Hausbank', 'lunchflow', x'00')").unwrap();
    let other = Client::on_disk();
    restore(&other, "", &copy(&client).await).await;
    let banks = &other.state().await["banks"];
    assert_eq!((&named(banks, "Bitcoin")["trouble"], &named(banks, "Hausbank")["trouble"]), (&Value::Null, &json!("access_missing")));
}

#[tokio::test]
async fn restoring_signs_the_others_out() {
    let client = household().await;
    client.change_password("", WORD).await;
    let phone = client.sign_in(WORD).await;
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await;
    let kim = client.accept(&code, "ein anderes Wort").await;
    for (method, path) in [("GET", "/backup"), ("GET", "/backups"), ("POST", "/backups")] {
        assert_eq!(kim.raw(method, path, vec![]).await.0, StatusCode::FORBIDDEN);
    }
    let file = copy(&client).await;
    assert_eq!(restore(&kim, "", &file).await.0, StatusCode::FORBIDDEN);

    let mut news = client.app.changes();
    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
    assert!(news.try_recv().is_ok());
    assert_eq!(client.raw("GET", "/state", vec![]).await.0, StatusCode::OK);
    assert_eq!(phone.raw("GET", "/state", vec![]).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(kim.raw("GET", "/state", vec![]).await.0, StatusCode::UNAUTHORIZED);
    client.sign_in("ein anderes Wort").await;
}

#[tokio::test]
async fn a_restore_changes_nothing_once_its_person_is_signed_out() {
    let client = household().await;
    client.change_password("", WORD).await;
    let file = copy(&client).await;
    client.act(json!({ "do": "deleteBooking", "id": client.booking("Kamera").await["id"] })).await;
    assert_eq!(client.ending("POST", "/backups/restore", FORM, form(&[], &file)).await, StatusCode::UNAUTHORIZED);
    assert!(!client.is_in().await);
    let client = client.sign_in(WORD).await;
    assert!(client.bookings().await.iter().all(|b| b["name"] != "Kamera"));
}

#[tokio::test]
async fn kept_copies_are_listed_fetched_restored_and_deleted() {
    let client = household().await;
    let name = client.ok("POST", "/backups", Value::Null).await["name"].as_str().unwrap().to_owned();
    std::fs::write(folder(&client).join("backups/holiday.txt"), "not a backup").unwrap();
    let all = client.ok("GET", "/backups", Value::Null).await;
    let list = all["list"].as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!((&list[0]["name"], &list[0]["sealed"], &list[0]["access"]), (&json!(name), &json!(false), &json!(false)));
    assert_eq!(all["sealed"], false);

    let (_, head, bytes) = client.full("GET", &format!("/backups/{name}"), "", vec![]).await;
    assert_eq!(list[0]["size"], bytes.len());
    assert!(head["content-disposition"].to_str().unwrap().contains(&name));

    client.act(json!({ "do": "addAccount", "name": "Später" })).await;
    client.ok("POST", &format!("/backups/{name}/restore"), json!({})).await;
    assert_eq!(client.state().await["accounts"].as_array().unwrap().len(), 1);

    for wrong in ["holiday.txt", "..%2fcoinrealm.db", "coinrealm-2020-01-01-000000.backup"] {
        assert_eq!(client.raw("GET", &format!("/backups/{wrong}"), vec![]).await.0, StatusCode::NOT_FOUND, "{wrong}");
        assert_eq!(client.raw("DELETE", &format!("/backups/{wrong}"), vec![]).await.0, StatusCode::NOT_FOUND, "{wrong}");
    }
    client.ok("DELETE", &format!("/backups/{name}"), Value::Null).await;
    assert_eq!(client.ok("GET", "/backups", Value::Null).await["list"], json!([]));
}

async fn list(client: &Client) -> usize {
    client.ok("GET", "/backups", Value::Null).await["list"].as_array().unwrap().len()
}

async fn look(client: &Client, at: DateTime) {
    clockwork::back_up(&client.app, at).await.unwrap();
}

#[tokio::test]
async fn automatic_copies_follow_the_plan() {
    let client = household().await;
    let plan = json!({ "on": true, "everyDays": 2, "at": "03:00", "keep": 2, "folder": "" });
    client.act(json!({ "do": "backups", "patch": { "plan": plan } })).await;
    look(&client, datetime(2026, 12, 1, 12, 0, 0, 0)).await;
    look(&client, datetime(2026, 12, 2, 2, 59, 0, 0)).await;
    assert_eq!(list(&client).await, 0);
    look(&client, datetime(2026, 12, 2, 3, 5, 0, 0)).await;
    assert_eq!(list(&client).await, 1);

    client.act(json!({ "do": "addAccount", "name": "Neu" })).await;
    look(&client, datetime(2026, 12, 3, 3, 5, 0, 0)).await;
    assert_eq!(list(&client).await, 1);
    look(&client, datetime(2026, 12, 4, 3, 5, 0, 0)).await;
    assert_eq!(list(&client).await, 2);
    // Nothing has changed since.
    look(&client, datetime(2026, 12, 6, 3, 5, 0, 0)).await;
    assert_eq!(list(&client).await, 2);

    let oldest = client.ok("GET", "/backups", Value::Null).await["list"][1]["name"].clone();
    client.act(json!({ "do": "addAccount", "name": "Noch eins" })).await;
    look(&client, datetime(2026, 12, 8, 3, 5, 0, 0)).await;
    let all = client.ok("GET", "/backups", Value::Null).await["list"].clone();
    assert_eq!(all.as_array().unwrap().len(), 2);
    assert!(all.as_array().unwrap().iter().all(|b| b["name"] != oldest));

    client.act(json!({ "do": "backups", "patch": { "plan": { "on": false } } })).await;
    client.act(json!({ "do": "addAccount", "name": "Und eins" })).await;
    look(&client, datetime(2026, 12, 30, 3, 5, 0, 0)).await;
    assert_eq!(client.ok("GET", "/backups", Value::Null).await["list"], all);
}

#[tokio::test]
async fn a_plan_has_to_make_sense() {
    let client = household().await;
    let elsewhere = folder(&client).join("else/where");
    for (plan, code) in [
        (json!({ "on": true, "everyDays": 0, "at": "03:00", "keep": 7, "folder": "" }), "backups_plan"),
        (json!({ "on": true, "everyDays": 1, "at": "25:00", "keep": 7, "folder": "" }), "backups_plan"),
        (json!({ "on": true, "everyDays": 1, "at": "03:00", "keep": 0, "folder": "" }), "backups_plan"),
        (json!({ "on": true, "everyDays": 1, "at": "03:00", "keep": 7, "folder": "not/absolute" }), "folder_unusable"),
        (json!({ "on": true, "everyDays": 1, "at": "03:00", "keep": 7, "folder": folder(&client).join("key") }), "folder_unusable"),
    ] {
        assert_eq!(client.refused(json!({ "do": "backups", "patch": { "plan": plan } })).await, code, "{plan}");
    }
    assert_eq!(client.state().await["backups"], json!({ "plan": { "on": true, "everyDays": 1, "at": "03:00", "keep": 7, "folder": "" }, "carry": false }));
    client.act(json!({ "do": "backups", "patch": { "plan": { "folder": elsewhere } } })).await;
    assert_eq!(client.ok("GET", "/backups", Value::Null).await["list"], json!([]));
    assert!(!folder(&client).join("else").exists(), "a folder is made for the first backup in it");
    client.ok("POST", "/backups", Value::Null).await;
    assert_eq!(std::fs::read_dir(elsewhere).unwrap().count(), 1);
}

#[tokio::test]
async fn a_restart_clears_what_a_crash_left_behind() {
    let client = household().await;
    let folder: Arc<_> = client.folder.clone().unwrap();
    std::fs::create_dir(folder.path().join("staging-x")).unwrap();
    std::fs::write(folder.path().join("staging-x/coinrealm.db"), "half").unwrap();
    drop(client);
    let client = Client::in_folder(folder.clone());
    assert!(!folder.path().join("staging-x").exists());
    named(&client.state().await["bookings"], "Kamera");
}

#[tokio::test]
async fn an_unlocked_copy_holds_no_secret_in_any_corner() {
    let client = household().await;
    client.act(json!({ "do": "ki", "patch": { "key": "sk-very-secret" } })).await;
    let sealed: Vec<u8> = client.app.db().query_row("SELECT value FROM secret", [], |r| r.get(0)).unwrap();
    let file = copy(&client).await;
    let magic = b"CoinRealm backup\n".len();
    let start = magic + 4 + u32::from_be_bytes(file[magic..magic + 4].try_into().unwrap()) as usize;
    let mut plain = vec![];
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&file[start..]), &mut plain).unwrap();
    assert!(has(&plain, b"Kamera") && has(&plain, PHOTO));
    assert!(!has(&plain, &sealed));
    for purpose in ["database", "vault"] {
        assert!(!has(&plain, &client.app.keybox.key(purpose).unwrap()));
    }
}

#[tokio::test]
async fn a_backup_without_keys_leaves_the_assistant_where_it_is() {
    let client = household().await;
    client.act(json!({ "do": "ki", "patch": { "on": true, "service": "ollama", "address": "http://192.168.1.9:11434", "model": "far" } })).await;
    let file = copy(&client).await;
    client.act(json!({ "do": "ki", "patch": { "service": "openai", "address": "", "key": "sk-1", "model": "here" } })).await;
    let before = client.state().await["ki"].clone();
    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
    assert_eq!(client.state().await["ki"], before);

    let fresh = Client::on_disk();
    assert_eq!(restore(&fresh, "", &file).await.0, StatusCode::OK);
    assert_eq!(fresh.state().await["ki"]["model"], "far");
}

#[tokio::test]
async fn a_backup_lets_nobody_back_in() {
    let client = household().await;
    client.change_password("", WORD).await;
    let code = client.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await;
    client.accept(&code, "mara mag meer").await;
    let file = copy(&client).await;
    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
    client.sign_in("mara mag meer").await;

    client.act(json!({ "do": "dropPartner" })).await;
    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
    assert_eq!(client.guest().barred("POST", "login", json!({ "password": "mara mag meer" })).await, (401, "wrongPassword".into()));
    assert_eq!(client.state().await["partner"]["joined"], false);

    let moved = Client::on_disk();
    assert_eq!(restore(&moved, WORD, &file).await.0, StatusCode::OK);
    moved.sign_in("mara mag meer").await;
}

#[tokio::test]
async fn the_plan_for_backups_is_that_of_the_server() {
    let client = household().await;
    client.act(json!({ "do": "backups", "patch": { "plan": { "on": true, "everyDays": 30, "at": "04:00", "keep": 1, "folder": "" } } })).await;
    let file = copy(&client).await;
    let other = Client::on_disk();
    assert_eq!(restore(&other, "", &file).await.0, StatusCode::OK);
    assert_eq!(other.ok("GET", "/backups", Value::Null).await["plan"]["everyDays"], 1);
}

#[tokio::test]
async fn a_backup_that_swells_without_end_is_turned_down() {
    use std::io::Write;
    let client = household().await;
    let file = copy(&client).await;
    let start = file.windows(2).position(|w| w == [0x1f, 0x8b]).unwrap();
    let mut packed = flate2::write::GzEncoder::new(file[..start].to_vec(), flate2::Compression::fast());
    let mut head = tar::Header::new_gnu();
    head.set_path("coinrealm.db").unwrap();
    head.set_size(200 << 20);
    head.set_cksum();
    packed.write_all(head.as_bytes()).unwrap();
    let nothing = vec![0; 1 << 20];
    for _ in 0..200 {
        packed.write_all(&nothing).unwrap();
    }
    assert_eq!(turned_down(&client, "", &packed.finish().unwrap()).await, "backup_too_large");
}

#[tokio::test]
async fn an_old_copy_neither_drops_the_second_factor_nor_brings_one_along() {
    let client = household().await;
    client.change_password("", WORD).await;
    let before = copy(&client).await;
    let secret = client.signin("POST", "me/totp", json!({})).await["secret"].as_str().unwrap().to_owned();
    client.signin("POST", "me/totp/confirm", json!({ "code": totp(&secret, 0) })).await;
    let after = copy(&client).await;

    assert_eq!(restore(&client, "", &before).await.0, StatusCode::OK);
    let me = client.signin("GET", "me", Value::Null).await;
    assert_eq!((&me["twoFactor"], &me["recoveryLeft"]), (&json!(true), &json!(10)));
    let phone = client.guest();
    assert_eq!(phone.signin("POST", "login", json!({ "password": WORD })).await, json!({ "step": "code" }));
    phone.signin("POST", "login/totp", json!({ "code": totp(&secret, 1) })).await;

    let moved = Client::on_disk();
    assert_eq!(restore(&moved, WORD, &after).await.0, StatusCode::OK);
    assert_eq!(moved.signin("GET", "me", Value::Null).await["twoFactor"], false);
}

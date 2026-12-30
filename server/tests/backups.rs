mod common;

use std::path::PathBuf;
use std::sync::Arc;

use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cashcalibur::app::App;
use cashcalibur::clockwork;
use cashcalibur::load::Limits;
use common::{Client, FORM, Fake, form, named, totp};
use jiff::civil::{DateTime, date, datetime};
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
    let (status, bytes) = client.raw("POST", "/backup", vec![]).await;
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
    client.later();
    let new = client.act(json!({ "do": "addAccount", "name": "Später" })).await;
    let ice = client.act(json!({ "do": "addBooking", "account": new, "name": "Eis", "amount": -300 })).await;
    client.act(json!({ "do": "deleteBooking", "id": ice })).await;
    assert_eq!(receipts(&client), 0);

    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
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
async fn another_website_cannot_have_a_backup_made() {
    let client = household().await;
    let elsewhere = [("host", "192.168.1.5:4480"), ("origin", "http://elsewhere.example")];
    assert_eq!(client.asking("POST", "/backup", &elsewhere, vec![]).await.0, StatusCode::UNAUTHORIZED);
    // A picture on its page could ask this way without saying where it stands.
    assert_eq!(client.raw("GET", "/backup", vec![]).await.0, StatusCode::METHOD_NOT_ALLOWED);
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

    assert_eq!(restore(&other, WORD, &file).await, (StatusCode::OK, json!({ "before": null, "unguarded": [] })));
    assert_eq!(other.guest().raw("GET", "/state", vec![]).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(other.booking("Kamera").await["receipt"], true);
    assert_eq!(receipts(&other), 1);
    assert!(other.app.keybox.state().recoverable, "the password that came along opens the key too");
    // The word that opened the copy also locks the next one.
    assert_eq!(restore(&client, "", &copy(&other).await).await.0, StatusCode::OK);
}

#[tokio::test]
async fn the_photo_of_a_person_goes_along_and_comes_back() {
    let client = household().await;
    let wear = |picture: Value| json!({ "do": "putPerson", "id": "1", "name": "Lina", "picture": picture });
    client.act(wear(json!({ "photo": STANDARD.encode(PHOTO) }))).await;
    let before = client.state().await["people"].clone();
    client.change_password("", WORD).await;
    let file = copy(&client).await;

    client.act(wear(json!("none"))).await;
    assert_eq!(client.raw("GET", "/people/1/photo", vec![]).await.0, StatusCode::NOT_FOUND);
    let other = Client::on_disk();
    for (server, word) in [(&client, ""), (&other, WORD)] {
        assert_eq!(restore(server, word, &file).await.0, StatusCode::OK);
        assert_eq!(server.state().await["people"], before);
        assert_eq!(server.raw("GET", "/people/1/photo", vec![]).await, (StatusCode::OK, PHOTO.to_vec()));
    }
}

#[tokio::test]
async fn a_copy_opens_with_the_password_of_its_time() {
    let client = household().await;
    client.change_password("", WORD).await;
    let old = copy(&client).await;
    assert_eq!(restore(&client, "", &old).await.0, StatusCode::OK);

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
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await["code"].clone();
    let kim = client.accept(&code, "ein anderes Wort").await;
    for (method, path) in [("POST", "/backup"), ("GET", "/backups"), ("POST", "/backups")] {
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

    for wrong in ["holiday.txt", "..%2fcashcalibur.db", "cashcalibur-2020-01-01-000000.backup"] {
        assert_eq!(client.raw("GET", &format!("/backups/{wrong}"), vec![]).await.0, StatusCode::NOT_FOUND, "{wrong}");
        assert_eq!(client.raw("DELETE", &format!("/backups/{wrong}"), vec![]).await.0, StatusCode::NOT_FOUND, "{wrong}");
    }
    client.ok("DELETE", &format!("/backups/{name}"), Value::Null).await;
    let left = client.ok("GET", "/backups", Value::Null).await["list"].clone();
    assert!(left.as_array().unwrap().iter().all(|b| b["name"] != name));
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
    std::fs::write(folder.path().join("staging-x/cashcalibur.db"), "half").unwrap();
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
    let code = client.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    client.accept(&code, "mara mag meer").await;
    let file = copy(&client).await;
    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
    client.sign_in("mara mag meer").await;

    client.act(json!({ "do": "dropPerson", "person": "2" })).await;
    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
    assert_eq!(client.guest().barred("POST", "login", json!({ "password": "mara mag meer" })).await, (401, "wrongPassword".into()));
    assert_eq!(client.state().await["people"][1]["joined"], false);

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
    let mut packed = begun(&copy(&client).await, 200 << 20);
    let nothing = vec![0; 1 << 20];
    for _ in 0..200 {
        packed.write_all(&nothing).unwrap();
    }
    assert_eq!(turned_down(&client, "", &packed.finish().unwrap()).await, "backup_too_large");
}

/// The start of a backup, up to a database that calls itself this large.
fn begun(file: &[u8], size: u64) -> flate2::write::GzEncoder<Vec<u8>> {
    let start = file.windows(2).position(|w| w == [0x1f, 0x8b]).unwrap();
    let mut packed = flate2::write::GzEncoder::new(file[..start].to_vec(), flate2::Compression::fast());
    let mut head = tar::Header::new_gnu();
    head.set_path("coinrealm.db").unwrap();
    head.set_size(size);
    head.set_cksum();
    std::io::Write::write_all(&mut packed, head.as_bytes()).unwrap();
    packed
}

/// A backup with another database in it, and `after` behind its end.
fn with_database(file: &[u8], database: &[u8], after: &[u8]) -> Vec<u8> {
    let start = file.windows(2).position(|w| w == [0x1f, 0x8b]).unwrap();
    let mut old = tar::Archive::new(flate2::read::GzDecoder::new(&file[start..]));
    let mut new = tar::Builder::new(flate2::write::GzEncoder::new(file[..start].to_vec(), flate2::Compression::fast()));
    for entry in old.entries().unwrap() {
        let mut entry = entry.unwrap();
        let name = entry.path().unwrap().to_str().unwrap().to_owned();
        let mut bytes = vec![];
        std::io::Read::read_to_end(&mut entry, &mut bytes).unwrap();
        if name == "coinrealm.db" {
            bytes = database.to_vec();
        }
        let mut head = tar::Header::new_gnu();
        head.set_size(bytes.len() as u64);
        head.set_mode(0o600);
        new.append_data(&mut head, name, bytes.as_slice()).unwrap();
    }
    [new.into_inner().unwrap().finish().unwrap(), after.to_vec()].concat()
}

/// The bytes of the database in a backup.
fn database(file: &[u8]) -> Vec<u8> {
    let start = file.windows(2).position(|w| w == [0x1f, 0x8b]).unwrap();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(&file[start..]));
    let mut database = tar.entries().unwrap().map(Result::unwrap).find(|e| e.path().unwrap().to_str() == Some("coinrealm.db")).unwrap();
    let mut bytes = vec![];
    std::io::Read::read_to_end(&mut database, &mut bytes).unwrap();
    bytes
}

/// A backup whose database went through some SQL.
fn changed(file: &[u8], sql: &str) -> Vec<u8> {
    let bytes = database(file);
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    db.deserialize_read_exact("main", bytes.as_slice(), bytes.len(), false).unwrap();
    db.execute_batch(sql).unwrap();
    with_database(file, &db.serialize("main").unwrap(), b"")
}

#[tokio::test]
async fn a_backup_that_could_not_be_used_afterwards_changes_nothing() {
    let client = household().await;
    let file = copy(&client).await;
    let before = client.state().await;
    let kept = receipts(&client);
    for sql in [
        "UPDATE clock SET rev = 9223372036854775806",
        "DELETE FROM clock",
        "UPDATE sqlite_sequence SET seq = 9223372036854775807 WHERE name = 'booking'",
        "UPDATE booking SET id = 9223372036854775807",
        "UPDATE booking SET name = CAST(X'41ff42' AS TEXT)",
        "UPDATE booking SET purpose = CAST(X'ff' AS TEXT)",
        "UPDATE booking SET day = 'gestern'",
        "UPDATE account SET stated_day = 'x', typed_day = 'x'",
        "INSERT INTO pref VALUES (1, 'theme', '{')",
        "INSERT OR REPLACE INTO setting VALUES ('ki', '{')",
        "INSERT OR REPLACE INTO setting VALUES ('ki', '5')",
        "INSERT OR REPLACE INTO setting VALUES ('rates', '5')",
        "CREATE TABLE more (a)",
        "CREATE TRIGGER more AFTER UPDATE ON clock BEGIN DELETE FROM booking; END",
        "PRAGMA user_version = 3",
    ] {
        assert_eq!(restore(&client, "", &changed(&file, sql)).await, (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": "backup_broken" })), "{sql}");
        assert_eq!(client.state().await, before, "{sql}");
    }
    assert_eq!(receipts(&client), kept);
    client.act(json!({ "do": "ki", "patch": { "on": false } })).await;
    assert_eq!(restore(&client, "", &changed(&file, "UPDATE clock SET rev = rev + 5")).await.0, StatusCode::OK);
    named(&client.state().await["bookings"], "Kamera");
}

#[tokio::test]
async fn bytes_behind_a_backup_make_no_room_for_a_larger_database() {
    let client = household().await;
    let file = copy(&client).await;
    let swollen = with_database(&file, &vec![0; 300 << 20], &vec![7; 8 << 20]);
    assert_eq!(turned_down(&client, "", &swollen).await, "backup_too_large_to_send");
}

/// Puts a file among the backups on the server and restores it from there.
async fn restore_from_folder(client: &Client, file: &[u8]) -> (StatusCode, Value) {
    let name = "cashcalibur-2026-12-20-030000.backup";
    std::fs::create_dir_all(folder(client).join("backups")).unwrap();
    std::fs::write(folder(client).join("backups").join(name), file).unwrap();
    client.send("POST", &format!("/backups/{name}/restore"), json!({})).await
}

#[tokio::test]
async fn a_backup_too_large_to_send_is_restored_from_the_folder() {
    let file = copy(&household().await).await;
    let size = database(&file).len() as u64;
    let server = |uploaded| {
        let folder = Arc::new(tempfile::TempDir::new().unwrap());
        let app = App::open(folder.path(), || date(2026, 12, 22)).unwrap();
        Client::of(app.holding(Limits { uploaded, ..Limits::default() }), Some(folder))
    };
    assert_eq!(restore(&server(size), "", &file).await.0, StatusCode::OK);

    let client = server(size - 1);
    assert_eq!(turned_down(&client, "", &file).await, "backup_too_large_to_send");
    assert_eq!(restore_from_folder(&client, &file).await.0, StatusCode::OK);
    assert_eq!(client.booking("Kamera").await["receipt"], true);
}

#[tokio::test]
async fn a_backup_in_the_folder_may_not_swell_without_end() {
    let client = household().await;
    let file = begun(&copy(&client).await, 1 << 50).finish().unwrap();
    assert_eq!(restore_from_folder(&client, &file).await, (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": "backup_too_large" })));
}

#[tokio::test]
async fn an_old_copy_does_not_drop_the_second_factor() {
    let client = household().await;
    client.change_password("", WORD).await;
    let before = copy(&client).await;
    let secret = client.signin("POST", "me/totp", json!({})).await["secret"].as_str().unwrap().to_owned();
    client.signin("POST", "me/totp/confirm", json!({ "code": totp(&secret, 0) })).await;

    assert_eq!(restore(&client, "", &before).await.0, StatusCode::OK);
    let me = client.signin("GET", "me", Value::Null).await;
    assert_eq!((&me["twoFactor"], &me["recoveryLeft"]), (&json!(true), &json!(5)));
    let phone = client.guest();
    assert_eq!(phone.signin("POST", "login", json!({ "password": WORD })).await, json!({ "step": "code" }));
    phone.signin("POST", "login/totp", json!({ "code": totp(&secret, 1) })).await;
}

/// Turns the second factor on with this code and returns the recovery codes.
async fn guard(client: &Client, ahead: i64) -> (String, Value) {
    let secret = client.signin("POST", "me/totp", json!({})).await["secret"].as_str().unwrap().to_owned();
    let answer = client.signin("POST", "me/totp/confirm", json!({ "code": totp(&secret, ahead) })).await;
    (secret, answer["codes"].clone())
}

/// A new device that has got the password right and still needs a code.
async fn at_the_code(client: &Client, password: &str) -> Client {
    let device = client.guest();
    assert_eq!(device.signin("POST", "login", json!({ "password": password })).await, json!({ "step": "code" }));
    device
}

#[tokio::test]
async fn the_second_factor_moves_to_another_server() {
    for carry in [false, true] {
        let client = household().await;
        client.change_password("", WORD).await;
        client.act(json!({ "do": "backups", "patch": { "carry": carry } })).await;
        let (secret, codes) = guard(&client, 0).await;
        let mara = client.invites("Mara", &[]).await;
        let (hers, _) = guard(&mara, 0).await;
        let file = copy(&client).await;

        let moved = Client::on_disk();
        assert_eq!(restore(&moved, WORD, &file).await, (StatusCode::OK, json!({ "before": null, "unguarded": [] })), "{carry}");
        let me = moved.signin("GET", "me", Value::Null).await;
        assert_eq!((&me["twoFactor"], &me["recoveryLeft"]), (&json!(true), &json!(5)));
        for (password, secret) in [(WORD, &secret), ("Mara mag das meer", &hers)] {
            at_the_code(&moved, password).await.signin("POST", "login/totp", json!({ "code": totp(secret, 1) })).await;
        }
        at_the_code(&moved, WORD).await.signin("POST", "login/totp", json!({ "code": codes[0] })).await;
        let again = at_the_code(&moved, WORD).await.barred("POST", "login/totp", json!({ "code": codes[0] })).await;
        assert_eq!(again, (401, "wrongCode".into()));

        let forgetful = moved.guest();
        assert_eq!(forgetful.barred("POST", "reset", json!({ "code": codes[0], "password": "brand new words" })).await, (401, "resetRefused".into()));
        forgetful.signin("POST", "reset", json!({ "code": codes[1], "password": "brand new words" })).await;
    }
}

#[tokio::test]
async fn a_code_that_was_used_before_the_move_is_used_up() {
    let client = household().await;
    client.change_password("", WORD).await;
    let (secret, _) = guard(&client, -1).await;
    let file = copy(&client).await;
    let used = totp(&secret, 0);
    at_the_code(&client, WORD).await.signin("POST", "login/totp", json!({ "code": used })).await;

    let moved = Client::on_disk();
    assert_eq!(restore(&moved, WORD, &file).await.0, StatusCode::OK);
    assert_eq!(at_the_code(&moved, WORD).await.barred("POST", "login/totp", json!({ "code": used })).await, (401, "wrongCode".into()));
}

#[tokio::test]
async fn an_older_backup_names_whose_second_factor_it_lacks() {
    let moved = Client::on_disk();
    let (status, answer) = restore(&moved, WORD, include_bytes!("backups/without-factors.backup")).await;
    assert_eq!((status, &answer["unguarded"]), (StatusCode::OK, &json!([{ "name": "", "owner": true }])));
    assert_eq!(moved.signin("GET", "me", Value::Null).await["twoFactor"], false);
    moved.sign_in(WORD).await.booking("Kamera").await;
}

async fn keep(client: &Client) -> String {
    client.ok("POST", "/backups", Value::Null).await["name"].as_str().unwrap().to_owned()
}

async fn kept(client: &Client) -> Vec<Value> {
    client.ok("GET", "/backups", Value::Null).await["list"].as_array().unwrap().clone()
}

#[tokio::test]
async fn a_damaged_receipt_is_left_out_of_a_backup_and_named() {
    let client = household().await;
    let camera = client.booking("Kamera").await["id"].clone();
    let receipt: String = client.app.db().query_row("SELECT receipt FROM booking WHERE receipt IS NOT NULL", [], |r| r.get(0)).unwrap();
    let account = client.account("Giro").await["id"].clone();
    let shoes = client.act(json!({ "do": "addBooking", "account": account, "name": "Schuhe", "amount": -8000 })).await;
    client.raw("PUT", &format!("/bookings/{}/receipt", shoes.as_str().unwrap()), PHOTO.to_vec()).await;
    let path = folder(&client).join("receipts").join(receipt);
    let whole = std::fs::read(&path).unwrap();

    for damaged in [&whole[..0], &whole[..whole.len() - 1]] {
        std::fs::write(&path, damaged).unwrap();
        let other = Client::on_disk();
        assert_eq!(restore(&other, "", &copy(&client).await).await.0, StatusCode::OK);
        assert_eq!(other.booking("Kamera").await["receipt"], Value::Null);
        assert_eq!(other.booking("Schuhe").await["receipt"], true);
        assert_eq!(receipts(&other), 1);
        assert_eq!(client.ok("GET", "/backups", Value::Null).await["lost"], json!([camera]));
        assert_eq!(other.ok("GET", "/backups", Value::Null).await["lost"], json!([]));
    }

    look(&client, datetime(2026, 12, 1, 12, 0, 0, 0)).await;
    look(&client, datetime(2026, 12, 2, 3, 5, 0, 0)).await;
    let all = client.ok("GET", "/backups", Value::Null).await;
    assert_eq!((all["list"].as_array().unwrap().len(), &all["trouble"], &all["lost"]), (1, &Value::Null, &json!([camera])));

    client.raw("PUT", &format!("/bookings/{}/receipt", camera.as_str().unwrap()), PHOTO.to_vec()).await;
    assert_eq!(client.ok("GET", "/backups", Value::Null).await["lost"], json!([]));
}

/// Whether anybody can read a file of the backup folder.
fn readable(folder: &std::path::Path) -> bool {
    std::fs::read_dir(folder).unwrap().any(|f| {
        let bytes = std::fs::read(f.unwrap().path()).unwrap();
        has(&bytes, b"\"lock\":null") || has(&bytes, b"SQLite format 3")
    })
}

#[tokio::test]
async fn a_first_password_seals_the_backups_from_before() {
    let client = household().await;
    let (first, second) = (keep(&client).await, keep(&client).await);
    let backups = folder(&client).join("backups");
    assert!(readable(&backups));

    client.change_password("", WORD).await;
    assert!(!readable(&backups));
    let list = kept(&client).await;
    assert_eq!(list.iter().map(|b| &b["name"]).collect::<Vec<_>>(), [&json!(second), &json!(first)]);
    assert!(list.iter().all(|b| b["sealed"] == true));

    let other = Client::on_disk();
    let (_, file) = client.raw("GET", &format!("/backups/{first}"), vec![]).await;
    assert_eq!(turned_down(&other, "", &file).await, "backup_locked");
    assert_eq!(restore(&other, WORD, &file).await.0, StatusCode::OK);
    assert_eq!(other.booking("Kamera").await["receipt"], true);
    keep(&other).await;
    assert_eq!(kept(&other).await[0]["sealed"], false, "no password came along");
}

/// Sends the backups to another folder.
async fn move_to(client: &Client, folder: &std::path::Path) {
    client.act(json!({ "do": "backups", "patch": { "plan": { "folder": folder } } })).await;
}

async fn trouble(client: &Client) -> Value {
    client.ok("GET", "/backups", Value::Null).await["trouble"].clone()
}

#[tokio::test]
async fn a_first_password_seals_the_backups_in_every_folder_there_was() {
    let client = household().await;
    let [first, second, third] = ["first", "second", "third"].map(|name| folder(&client).join(name));
    for folder in [&first, &second, &third] {
        move_to(&client, folder).await;
        keep(&client).await;
    }
    // A share that is not there on the day of the password.
    let away = folder(&client).join("away");
    std::fs::rename(&second, &away).unwrap();
    client.change_password("", WORD).await;
    assert!(!readable(&first) && !readable(&third));
    assert_eq!(trouble(&client).await, Value::Null);

    std::fs::rename(&away, &second).unwrap();
    look(&client, datetime(2026, 12, 1, 12, 0, 0, 0)).await;
    assert!(!readable(&second));
}

#[tokio::test]
async fn backups_that_could_not_be_sealed_are_named_and_tried_again_without_a_plan() {
    let client = household().await;
    client.act(json!({ "do": "backups", "patch": { "plan": { "on": false } } })).await;
    keep(&client).await;
    let elsewhere = folder(&client).join("elsewhere");
    move_to(&client, &elsewhere).await;
    keep(&client).await;
    let (backups, aside) = (folder(&client).join("backups"), folder(&client).join("aside"));
    std::fs::rename(&backups, &aside).unwrap();
    std::fs::write(&backups, "in the way").unwrap();
    client.change_password("", WORD).await;
    assert!(!readable(&elsewhere), "one folder does not hold up the other");
    assert_eq!(trouble(&client).await, "backups_unsealed");

    std::fs::remove_file(&backups).unwrap();
    std::fs::rename(&aside, &backups).unwrap();
    look(&client, datetime(2026, 12, 1, 12, 0, 0, 0)).await;
    assert!(!readable(&backups));
    assert_eq!(trouble(&client).await, Value::Null);
}

#[tokio::test]
async fn readable_backups_beside_a_password_are_sealed_after_an_update() {
    let client = household().await;
    client.act(json!({ "do": "backups", "patch": { "plan": { "on": false } } })).await;
    let file = folder(&client).join("backups").join(keep(&client).await);
    let open = std::fs::read(&file).unwrap();
    client.change_password("", WORD).await;
    std::fs::write(&file, open).unwrap();
    client.app.db().execute("DELETE FROM setting WHERE key = 'backups_open'", []).unwrap();

    look(&client, datetime(2026, 12, 1, 12, 0, 0, 0)).await;
    assert!(!readable(&folder(&client).join("backups")));
    let other = Client::on_disk();
    assert_eq!(restore(&other, WORD, &std::fs::read(&file).unwrap()).await.0, StatusCode::OK);
    assert_eq!(other.booking("Kamera").await["receipt"], true);
}

#[tokio::test]
async fn a_restore_seals_everything_even_if_nobody_waits_for_it() {
    let client = household().await;
    client.change_password("", WORD).await;
    let file = copy(&client).await;

    let other = household().await;
    keep(&other).await;
    let locked = || other.app.db().query_row("SELECT password IS NOT NULL FROM person WHERE owner", [], |r| r.get::<_, bool>(0)).unwrap();
    let hangs_up = async {
        while !locked() {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
    };
    tokio::select! {
        _ = restore(&other, WORD, &file) => panic!("the restore was over too soon"),
        () = hangs_up => {}
    }
    let _done = tokio::time::timeout(std::time::Duration::from_secs(30), other.app.sign_in_turn.lock()).await.unwrap();
    assert!(!readable(&folder(&other).join("backups")));
}

#[tokio::test]
async fn a_password_from_a_backup_seals_the_backups_that_are_here() {
    let client = household().await;
    client.change_password("", WORD).await;
    let file = copy(&client).await;

    let other = household().await;
    keep(&other).await;
    assert_eq!(restore(&other, WORD, &file).await.0, StatusCode::OK);
    assert!(!readable(&folder(&other).join("backups")));
    assert_eq!(kept(&other).await.len(), 2);
}

#[tokio::test]
async fn a_restore_leaves_everybody_the_password_of_today() {
    let client = household().await;
    client.change_password("", WORD).await;
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await["code"].clone();
    let invited = copy(&client).await;
    let kim = client.accept(&code, "ein anderes Wort").await;
    let joined = copy(&client).await;
    kim.change_password("ein anderes Wort", "kims neues Wort").await;
    let secret = kim.signin("POST", "me/totp", json!({})).await["secret"].as_str().unwrap().to_owned();
    kim.signin("POST", "me/totp/confirm", json!({ "code": totp(&secret, 0) })).await;

    for file in [joined, invited] {
        assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
        assert_eq!(client.state().await["people"][1]["joined"], true);
        let phone = client.guest();
        assert_eq!(phone.barred("POST", "login", json!({ "password": "ein anderes Wort" })).await, (401, "wrongPassword".into()));
        assert_eq!(phone.signin("POST", "login", json!({ "password": "kims neues Wort" })).await, json!({ "step": "code" }));
    }
}

#[tokio::test]
async fn a_restore_shares_no_account_that_is_not_shared_any_more() {
    let client = household().await;
    client.change_password("", WORD).await;
    client.act(json!({ "do": "addAccount", "name": "Tagesgeld" })).await;
    let (giro, savings) = (client.account("Giro").await["id"].clone(), client.account("Tagesgeld").await["id"].clone());
    let code = client.act(json!({ "do": "invite", "name": "Mara", "sees": [giro, savings] })).await["code"].clone();
    client.accept(&code, "mara mag meer").await;
    let file = copy(&client).await;

    client.act(json!({ "do": "share", "account": savings, "with": [] })).await;
    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
    assert_eq!((&client.account("Giro").await["shared"], &client.account("Tagesgeld").await["shared"]), (&json!(["2"]), &json!([])));
    let seen = client.sign_in("mara mag meer").await.state().await["accounts"].clone();
    assert_eq!((seen.as_array().unwrap().len(), &seen[0]["id"]), (1, &giro));
}

#[tokio::test]
async fn a_restore_lets_nobody_see_an_account_they_have_not_agreed_to() {
    let client = household().await;
    client.change_password("", WORD).await;
    let mara = client.invites("Mara", &[]).await;
    let mut ids = vec![];
    for name in ["Offen", "Angenommen", "Abgelehnt", "Zurückgenommen"] {
        ids.push(client.act(json!({ "do": "addAccount", "name": name, "shared": ["2"] })).await);
    }
    let file = copy(&client).await;
    for (id, agree) in [(&ids[1], true), (&ids[2], false)] {
        mara.act(json!({ "do": "answerOffer", "account": id, "agree": agree })).await;
    }
    client.act(json!({ "do": "share", "account": ids[3], "with": [] })).await;

    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
    let state = client.sign_in("Mara mag das meer").await.state().await;
    let offered: Vec<&Value> = state["offers"].as_array().unwrap().iter().map(|o| &o["name"]).collect();
    assert_eq!((&state["accounts"], offered), (&json!([]), vec![&json!("Offen"), &json!("Angenommen")]));
}

/// Lina and Mara with a common goal, to which both have added something.
async fn savers() -> (Client, Client) {
    let lina = household().await;
    lina.change_password("", WORD).await;
    let mara = lina.invites("Mara", &["Giro"]).await;
    let giro = lina.account("Giro").await["id"].clone();
    let goal = json!({ "name": "Sofa", "art": "sofa", "target": 90_000, "monthly": 0, "account": giro, "shared": ["2"] });
    lina.act(json!({ "do": "putGoal", "goal": goal })).await;
    for (who, amount) in [(&lina, 3_000), (&mara, 2_000)] {
        let mut part = who.state().await["goals"][0].clone();
        part["account"] = giro.clone();
        who.act(json!({ "do": "putGoal", "goal": part })).await;
        who.act(json!({ "do": "payIn", "id": part["id"], "amount": amount })).await;
    }
    (lina, mara)
}

#[tokio::test]
async fn a_common_goal_comes_back_with_what_everybody_has_saved() {
    let (lina, mara) = savers().await;
    let file = copy(&lina).await;
    let before = lina.state().await["goals"].clone();
    lina.act(json!({ "do": "payIn", "id": before[0]["id"], "amount": 500 })).await;
    mara.act(json!({ "do": "payIn", "id": mara.state().await["goals"][0]["id"], "amount": 500 })).await;
    assert_eq!(restore(&lina, "", &file).await.0, StatusCode::OK);
    assert_eq!(lina.state().await["goals"], before);
    assert_eq!(before[0]["joint"]["people"][1], json!({ "person": "2", "saved": 2_000, "day": "2026-12-22" }));
}

#[tokio::test]
async fn a_restore_puts_nobody_back_into_a_goal_they_have_left() {
    let (lina, mara) = savers().await;
    let file = copy(&lina).await;
    mara.act(json!({ "do": "leaveGoal", "id": mara.state().await["goals"][0]["id"] })).await;
    lina.act(json!({ "do": "share", "account": lina.account("Giro").await["id"], "with": [] })).await;
    assert_eq!(restore(&lina, "", &file).await.0, StatusCode::OK);
    let (hers, own) = (lina.state().await["goals"].clone(), lina.sign_in("Mara mag das meer").await.state().await["goals"].clone());
    assert_eq!((&hers[0]["saved"], &hers[0]["joint"], hers.as_array().unwrap().len()), (&json!(3_000), &Value::Null, 1));
    assert_eq!((&own[0]["saved"], &own[0]["joint"], &own[0]["account"]), (&json!(2_000), &Value::Null, &Value::Null));
}

#[tokio::test]
async fn a_restore_keeps_what_it_replaces() {
    let client = household().await;
    let old = copy(&client).await;
    client.act(json!({ "do": "addAccount", "name": "Später" })).await;
    let (_, answer) = restore(&client, "", &old).await;
    assert!(client.state().await["accounts"].as_array().unwrap().iter().all(|a| a["name"] != "Später"));

    let list = kept(&client).await;
    assert_eq!((list.len(), &list[0]["name"]), (1, &answer["before"]));
    client.ok("POST", &format!("/backups/{}/restore", answer["before"].as_str().unwrap()), json!({})).await;
    client.account("Später").await;
}

#[tokio::test]
async fn a_restore_pushes_out_no_backup() {
    let client = household().await;
    client.act(json!({ "do": "backups", "patch": { "plan": { "keep": 1 } } })).await;
    look(&client, datetime(2026, 12, 1, 12, 0, 0, 0)).await;
    look(&client, datetime(2026, 12, 2, 3, 5, 0, 0)).await;
    let name = kept(&client).await[0]["name"].clone();
    for count in [2, 3] {
        client.ok("POST", &format!("/backups/{}/restore", name.as_str().unwrap()), json!({})).await;
        let list = kept(&client).await;
        assert_eq!((list.len(), list.iter().any(|b| b["name"] == name)), (count, true));
    }
    look(&client, datetime(2026, 12, 3, 3, 5, 0, 0)).await;
    assert_eq!(list(&client).await, 1);
}

#[tokio::test]
async fn nothing_is_replaced_that_cannot_be_kept() {
    let client = household().await;
    let old = copy(&client).await;
    client.act(json!({ "do": "addAccount", "name": "Später" })).await;
    let gone = folder(&client).join("disk");
    client.act(json!({ "do": "backups", "patch": { "plan": { "folder": gone } } })).await;
    std::fs::write(&gone, "not a folder").unwrap();
    assert_eq!(turned_down(&client, "", &old).await, "backup_before_failed");

    let other = household().await;
    other.change_password("", WORD).await;
    assert_eq!(turned_down(&client, WORD, &copy(&other).await).await, "backup_before_failed");
    client.account("Später").await;
    assert_eq!(client.ok("GET", "/encryption", Value::Null).await["sealed"], false);
}

#[tokio::test]
async fn a_new_password_makes_a_backup_due() {
    let client = household().await;
    client.change_password("", WORD).await;
    look(&client, datetime(2026, 12, 1, 12, 0, 0, 0)).await;
    look(&client, datetime(2026, 12, 2, 3, 5, 0, 0)).await;
    look(&client, datetime(2026, 12, 3, 3, 5, 0, 0)).await;
    assert_eq!(list(&client).await, 1);

    client.change_password(WORD, "ein neues Wort").await;
    look(&client, datetime(2026, 12, 4, 3, 5, 0, 0)).await;
    let all = kept(&client).await;
    assert_eq!(all.len(), 2);
    let (_, file) = client.raw("GET", &format!("/backups/{}", all[0]["name"].as_str().unwrap()), vec![]).await;
    assert_eq!(restore(&Client::on_disk(), "ein neues Wort", &file).await.0, StatusCode::OK);
}

#[tokio::test]
async fn the_next_backup_clears_what_a_crash_left_of_one() {
    let client = household().await;
    let first = keep(&client).await;
    let backups = folder(&client).join("backups");
    std::fs::write(backups.join(".cashcalibur-Ab12Cd"), "half").unwrap();
    std::fs::write(backups.join("holiday.txt"), "not a backup").unwrap();
    let second = keep(&client).await;
    let mut names: Vec<_> = std::fs::read_dir(&backups).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, [first, second, "holiday.txt".into()]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_backup_is_as_open_as_the_files_beside_it() {
    use std::os::unix::fs::PermissionsExt;
    let client = household().await;
    let backups = folder(&client).join("backups");
    let name = keep(&client).await;
    std::fs::write(backups.join("holiday.txt"), "not a backup").unwrap();
    let mode = |name: &str| backups.join(name).metadata().unwrap().permissions().mode();
    assert_eq!(mode(&name), mode("holiday.txt"));
}

/// A server on disk that is connected to a bank at the fake.
async fn with_bank(fake: &Fake, way: &str, fields: Value) -> Client {
    let folder = Arc::new(tempfile::TempDir::new().unwrap());
    let app = App::open(folder.path(), || date(2026, 12, 22)).unwrap().instead(&fake.url);
    let client = Client::of(app, Some(folder)).begun().await;
    client.ok("POST", "/banks", json!({ "since": 0, "way": way, "name": "Bank", "fields": fields })).await;
    client
}

fn synced(client: &Client, at: &str) {
    for table in ["bank", "account"] {
        client.app.db().execute(&format!("UPDATE {table} SET synced_at = ?"), [at]).unwrap();
    }
}

#[tokio::test]
async fn a_fetch_from_before_a_restore_is_dropped() {
    let fake = Fake::start().await;
    let bookings = |name: &str| json!({ "transactions": [{ "id": name, "accountId": 7, "amount": -5, "currency": "EUR", "date": "2026-12-20", "merchant": name, "isPending": false }] });
    fake.answer(
        "GET /api/v1/accounts",
        json!({ "accounts": [{ "id": 7, "name": "Checking", "institution_name": "Harbor", "currency": "EUR", "status": "ACTIVE" }] }),
    );
    fake.answer("GET /api/v1/accounts/7/transactions", bookings("Kiosk"));
    fake.answer("GET /api/v1/accounts/7/balance", json!({ "balance": { "amount": 100, "currency": "EUR" } }));
    fake.refuse("GET /api/v1/accounts/7/holdings", 501);
    let client = with_bank(&fake, "lunchflow", json!({ "key": "k-1" })).await;
    synced(&client, "2026-09-20T03:00:00Z");
    let old = copy(&client).await;
    synced(&client, "2026-12-21T03:00:00Z");
    fake.answer("GET /api/v1/accounts/7/transactions", bookings("Bakery"));

    let (held, asked) = (fake.hold().await, fake.asked().len());
    let late = client.ok("POST", "/banks/Bank/fetch", json!({}));
    let meanwhile = async {
        while fake.asked().len() == asked {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert_eq!(restore(&client, "", &old).await.0, StatusCode::OK);
        drop(held);
    };
    tokio::join!(late, meanwhile);
    let state = client.state().await;
    assert!(state["bookings"].as_array().unwrap().iter().all(|b| b["name"] != "Bakery"));
    assert_eq!((&state["banks"][0]["synced"], &state["banks"][0]["trouble"]), (&json!("2026-09-20T03:00:00Z"), &Value::Null));

    client.ok("POST", "/banks/Bank/fetch", json!({})).await;
    assert_eq!(fake.last("GET /api/v1/accounts/7/transactions").query, "from=2026-09-06");
    client.booking("Bakery").await;
}

#[tokio::test]
async fn a_bank_that_was_still_loading_starts_over_after_a_restore() {
    let fake = Fake::start().await;
    let account = json!({ "id": "m1", "balance": 0, "creditLimit": 0, "type": "black", "currencyCode": 978, "maskedPan": [], "iban": null });
    fake.answer("GET /personal/client-info", json!({ "accounts": [account] }));
    fake.answer("GET /personal/statement/m1/*", json!([]));
    let client = with_bank(&fake, "monobank", json!({ "token": "tok" })).await;
    let old = copy(&client).await;
    client.ok("POST", "/banks/Bank/fetch", json!({})).await;
    assert_eq!(restore(&client, "", &old).await.0, StatusCode::OK);

    client.ok("POST", "/banks/Bank/fetch", json!({})).await;
    let asked: Vec<String> = fake.asked().into_iter().map(|a| a.what).collect();
    let end = |statement: &str| statement.rsplit('/').next().unwrap().parse::<i64>().unwrap();
    assert_eq!(asked.iter().filter(|a| a.ends_with("client-info")).count(), 2);
    assert!(end(asked.last().unwrap()) >= end(&asked[1]), "the newest month comes first again");
}

#[tokio::test]
async fn whoever_was_taken_out_stays_out_after_the_password_was_gone_for_a_while() {
    let client = household().await;
    client.change_password("", WORD).await;
    let code = client.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    let mara = client.accept(&code, "mara mag meer").await;
    guard(&mara, 0).await;
    let file = copy(&client).await;
    client.act(json!({ "do": "dropPerson", "person": "2" })).await;
    client.remove_password(WORD).await;

    assert_eq!(restore(&client, WORD, &file).await.0, StatusCode::OK);
    assert_eq!(client.guest().barred("POST", "login", json!({ "password": "mara mag meer" })).await, (401, "wrongPassword".into()));
    assert_eq!(client.state().await["people"][1]["joined"], false);
    let factors = "SELECT (SELECT count(*) FROM second_factor) + (SELECT count(*) FROM recovery_code)";
    assert_eq!(client.app.db().query_row(factors, [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[tokio::test]
async fn a_restore_gives_no_number_a_second_time() {
    let client = household().await;
    let old = copy(&client).await;
    let savings = client.act(json!({ "do": "addAccount", "name": "Tagesgeld" })).await;
    assert_eq!(restore(&client, "", &old).await.0, StatusCode::OK);
    let new = client.act(json!({ "do": "addAccount", "name": "Urlaub" })).await;
    assert!(new.as_str().unwrap().parse::<i64>().unwrap() > savings.as_str().unwrap().parse::<i64>().unwrap(), "{new} after {savings}");
}

#[tokio::test]
async fn a_restore_wants_a_sign_in_from_moments_ago() {
    let client = household().await;
    client.change_password("", WORD).await;
    let file = copy(&client).await;
    let name = keep(&client).await;
    client.app.db().execute("UPDATE session SET signed_at = '2026-01-01T00:00:00Z'", []).unwrap();
    let again = (StatusCode::FORBIDDEN, json!({ "error": "signInAgain", "askPassword": true }));
    assert_eq!(restore(&client, "", &file).await, again);
    assert_eq!(client.send("POST", &format!("/backups/{name}/restore"), json!({})).await, again);
    client.signin("POST", "me/confirm", json!({ "password": WORD })).await;
    assert_eq!(restore(&client, "", &file).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_restore_may_take_longer_to_arrive_than_a_sign_in_stays_fresh() {
    let client = household().await;
    client.change_password("", WORD).await;
    let file = copy(&client).await;
    let ages = "UPDATE session SET signed_at = '2026-01-01T00:00:00Z'";
    assert_eq!(client.meanwhile(ages, "POST", "/backups/restore", FORM, form(&[], &file)).await, StatusCode::OK);
}

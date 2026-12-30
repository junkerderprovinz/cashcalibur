//! What somebody finds who gets hold of the data folder.

mod common;

use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cashcalibur::app::App;
use cashcalibur::keybox::{self, Ids, Keybox};
use cashcalibur::locked;
use common::{Client, Console};
use futures_util::future::join_all;
use http_body_util::BodyExt;
use jiff::civil::date;
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";
const WORD: &str = "ein langes Wort";
const NEW_WORD: &str = "ein neues Wort";
const PARTNERS: &str = "ein anderes Wort";

fn has(bytes: &[u8], text: &[u8]) -> bool {
    bytes.windows(text.len()).any(|w| w == text)
}

fn on(folder: &Path, machine: &str) -> Arc<Keybox> {
    Arc::new(Keybox::on(&folder.join("key"), Ids { good: vec![machine.to_owned()], weak: vec![] }).unwrap())
}

fn start(folder: &Path, keybox: Arc<Keybox>) -> App {
    App::unlocked(folder, keybox, || date(2026, 12, 22)).unwrap()
}

/// Writes a password down the way the sign-in does.
fn write_down(app: &App, hash: Option<&str>) {
    app.db().execute("UPDATE person SET password = ? WHERE id = 1", [hash]).unwrap();
}

/// A data folder with a password, last used on this machine.
async fn folder_of(machine: &str) -> TempDir {
    let folder = TempDir::new().unwrap();
    let app = start(folder.path(), on(folder.path(), machine));
    keybox::password_coming(&app, WORD).await.unwrap();
    write_down(&app, Some("a hash"));
    keybox::password_used(&app, WORD).await;
    folder
}

/// A server with a giro account whose key a password seals to this machine.
async fn at_home() -> Client {
    let folder = Arc::new(TempDir::new().unwrap());
    let app = start(folder.path(), on(folder.path(), "server-one"));
    Client::of(app, Some(folder)).begun().await
}

/// The data folder in the hands of somebody else.
fn stolen(client: &Client) -> TempDir {
    let copy = TempDir::new().unwrap();
    for file in std::fs::read_dir(client.folder.as_ref().unwrap().path()).unwrap().map(Result::unwrap) {
        if file.file_type().unwrap().is_file() {
            std::fs::copy(file.path(), copy.path().join(file.file_name())).unwrap();
        }
    }
    copy
}

/// Whether a stolen folder is locked and opens with this password.
fn opens_with(client: &Client, password: &str) -> bool {
    let copy = stolen(client);
    let keybox = on(copy.path(), "server-two");
    assert!(keybox.state().locked);
    keybox.unlock(password).unwrap()
}

/// The server as it starts in a folder from another machine.
fn moved(folder: &Path) -> Router {
    moved_behind(folder, "")
}

fn moved_behind(folder: &Path, proxies: &str) -> Router {
    let keybox = on(folder, "server-two");
    assert!(keybox.state().locked);
    let dir = folder.to_owned();
    locked::router(keybox.clone(), proxies, move || Ok(start(&dir, keybox.clone()))).unwrap()
}

async fn ask(router: &Router, method: &str, path: &str, origin: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder().method(method).uri(path).header("content-type", "application/json").header("host", "home").header("origin", origin);
    send(router, request.body(Body::from(body.to_string())).unwrap()).await
}

async fn send(router: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let answer = router.clone().oneshot(request).await.unwrap();
    let status = answer.status();
    (status, serde_json::from_slice(&answer.into_body().collect().await.unwrap().to_bytes()).unwrap_or(Value::Null))
}

async fn open_with(router: &Router, secret: &str) -> (StatusCode, Value) {
    send(router, a_try(1, secret)).await
}

fn a_try(host: u8, secret: &str) -> Request<Body> {
    a_try_from([192, 0, 2, host], secret)
}

fn a_try_from(address: impl Into<IpAddr>, secret: &str) -> Request<Body> {
    let request = Request::post("/api/start-secret").header("content-type", "application/json").header("host", "home").header("origin", "http://home");
    let request = request.extension(ConnectInfo(SocketAddr::new(address.into(), 50000)));
    request.body(Body::from(json!({ "secret": secret }).to_string())).unwrap()
}

/// A try that a proxy hands on for somebody else.
fn passed_on(from: &str, secret: &str) -> Request<Body> {
    let mut request = a_try(7, secret);
    request.headers_mut().insert("x-forwarded-for", from.parse().unwrap());
    request
}

/// The answers to wrong tries that arrive together: how many were wrong and how
/// many came to a full house.
async fn at_once(router: &Router, tries: impl Iterator<Item = Request<Body>>) -> (usize, usize) {
    let answers = join_all(tries.map(|t| send(router, t))).await;
    let count = |status, code| answers.iter().filter(|a| **a == (status, json!({ "error": code }))).count();
    (count(StatusCode::FORBIDDEN, "start_secret"), count(StatusCode::TOO_MANY_REQUESTS, "start_busy"))
}

#[tokio::test]
async fn a_copy_of_the_database_alone_opens_nothing() {
    let client = Client::on_disk().begun().await;
    let folder = client.folder.clone().unwrap();
    client.app.db().query_row("PRAGMA wal_checkpoint", [], |_| Ok(())).unwrap();
    client.act(json!({ "do": "addAccount", "name": "Sparschwein" })).await;
    for (name, text) in [("cashcalibur.db", "Giro"), ("cashcalibur.db-wal", "Sparschwein")] {
        let bytes = std::fs::read(folder.path().join(name)).unwrap();
        assert!(bytes.len() > 4096 && !has(&bytes, text.as_bytes()) && !has(&bytes, b"CREATE TABLE"), "{name}");
        assert!(!bytes.starts_with(b"SQLite format 3"));
    }
    let copy = TempDir::new().unwrap();
    std::fs::copy(folder.path().join("cashcalibur.db"), copy.path().join("cashcalibur.db")).unwrap();
    let plain = Connection::open(copy.path().join("cashcalibur.db")).unwrap();
    assert!(plain.query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get::<_, i64>(0)).is_err());
    let temp_store: i64 = client.app.db().pragma_query_value(None, "temp_store", |r| r.get(0)).unwrap();
    assert_eq!(temp_store, 2, "temporary files would lie readable on the disk");
}

#[tokio::test]
async fn a_receipt_is_unreadable_on_the_disk() {
    let client = Client::on_disk().begun().await;
    let account = client.account("Giro").await["id"].clone();
    let id = client.act(json!({ "do": "addBooking", "account": account, "name": "Kamera", "amount": -30000 })).await;
    let path = format!("/bookings/{}/receipt", id.as_str().unwrap());
    client.raw("PUT", &path, PHOTO.to_vec()).await;
    let file = std::fs::read_dir(client.folder.as_ref().unwrap().path().join("receipts")).unwrap().next().unwrap().unwrap();
    let bytes = std::fs::read(file.path()).unwrap();
    assert!(!has(&bytes, b"a photo") && !bytes.starts_with(&PHOTO[..3]));
    assert_eq!(client.raw("GET", &path, vec![]).await, (StatusCode::OK, PHOTO.to_vec()));
}

#[tokio::test]
async fn the_photo_of_a_person_is_unreadable_in_a_stolen_folder() {
    let client = at_home().await;
    client.change_password("", WORD).await;
    client.act(json!({ "do": "putPerson", "id": "1", "name": "Lina", "picture": { "photo": STANDARD.encode(PHOTO) } })).await;
    assert_eq!(client.raw("GET", "/people/1/photo", vec![]).await, (StatusCode::OK, PHOTO.to_vec()));
    let copy = stolen(&client);
    for file in std::fs::read_dir(copy.path()).unwrap().map(Result::unwrap) {
        assert!(!has(&std::fs::read(file.path()).unwrap(), b"a photo"), "{}", file.path().display());
    }
    assert!(opens_with(&client, WORD));
}

#[tokio::test]
async fn a_missing_key_is_not_replaced_beside_a_database() {
    let client = Client::on_disk().begun().await;
    let folder = client.folder.clone().unwrap();
    drop(client);
    let (key, aside) = (folder.path().join("key"), folder.path().join("aside"));
    std::fs::rename(&key, &aside).unwrap();
    assert!(App::open(folder.path(), || date(2026, 12, 22)).is_err());
    assert!(!key.exists());

    Keybox::on(&key, Ids::default()).unwrap();
    assert!(App::open(folder.path(), || date(2026, 12, 22)).is_err(), "the key of another folder");
    std::fs::rename(&aside, &key).unwrap();
    assert_eq!(Client::in_folder(folder).account("Giro").await["name"], "Giro");
}

#[tokio::test]
async fn the_same_machine_starts_without_anyone_there() {
    let folder = folder_of("server-one").await;
    let keybox = on(folder.path(), "server-one");
    assert!(!keybox.state().readable);
    let app = start(folder.path(), keybox);
    assert_eq!(app.db().query_row("SELECT password FROM person", [], |r| r.get::<_, String>(0)).unwrap(), "a hash");
}

#[tokio::test(start_paused = true)]
async fn a_moved_folder_waits_for_the_password() {
    let console = Console::open();
    let folder = folder_of("server-one").await;
    let router = moved(folder.path());
    assert_eq!(ask(&router, "GET", "/health", "http://home", Value::Null).await.0, StatusCode::OK);
    let session = json!({ "fresh": false, "locked": true, "signedIn": false, "waitsForKey": true });
    assert_eq!(ask(&router, "GET", "/api/session", "http://home", Value::Null).await, (StatusCode::OK, session));
    for (method, path) in [
        ("GET", "/api/state"),
        ("POST", "/api/do"),
        ("POST", "/api/signin/v1/login"),
        ("POST", "/api/signin/v1/reset-code"),
        ("GET", "/api/start-secret"),
        ("GET", "/api/backup"),
    ] {
        assert_eq!(ask(&router, method, path, "http://home", Value::Null).await, (StatusCode::LOCKED, json!({ "error": "start_locked" })), "{path}");
    }

    assert!(console.codes().is_empty());

    assert_eq!(open_with(&router, "ein falsches Wort").await, (StatusCode::FORBIDDEN, json!({ "error": "start_secret" })));
    assert_eq!(open_with(&router, &"a".repeat(100 << 10)).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    let stranger = ask(&router, "POST", "/api/start-secret", "http://elsewhere", json!({ "secret": WORD })).await;
    assert_eq!(stranger.0, StatusCode::UNAUTHORIZED);
    assert_eq!(open_with(&router, WORD).await, (StatusCode::OK, json!({})));

    let session = ask(&router, "GET", "/api/session", "http://home", Value::Null).await.1;
    assert_eq!((&session["waitsForKey"], &session["locked"], &session["signedIn"]), (&Value::Null, &json!(true), &json!(false)));
    assert_eq!(ask(&router, "GET", "/api/state", "http://home", Value::Null).await.1["error"], "signed_out");
    assert!(!on(folder.path(), "server-two").state().locked, "the next start needs nobody");
}

#[tokio::test(start_paused = true)]
async fn too_many_tries_at_once_are_turned_away() {
    let folder = folder_of("server-one").await;
    let router = moved(folder.path());
    assert_eq!(at_once(&router, (1..=8).map(|host| a_try(host, "ein falsches Wort"))).await, (6, 2));
    assert_eq!(open_with(&router, WORD).await.0, StatusCode::OK);
}

#[tokio::test(start_paused = true)]
async fn one_address_does_not_keep_the_others_out() {
    let folder = folder_of("server-one").await;
    let router = moved(folder.path());
    let flood = |host| (0..8).map(move |_| a_try(host, "ein falsches Wort"));
    let (stranger, owner) = tokio::join!(at_once(&router, flood(7)), open_with(&router, WORD));
    assert_eq!((stranger, owner.0), ((1, 7), StatusCode::OK));
}

#[tokio::test(start_paused = true)]
async fn everybody_behind_a_proxy_shares_all_places_but_one() {
    let folder = folder_of("server-one").await;
    let router = moved(folder.path());
    let flood = (0..8).map(|n| passed_on(&format!("198.51.100.{n}"), "ein falsches Wort"));
    let (proxy, owner) = tokio::join!(at_once(&router, flood), open_with(&router, WORD));
    assert_eq!((proxy, owner.0), ((5, 3), StatusCode::OK));
}

#[tokio::test(start_paused = true)]
async fn a_named_proxy_tells_who_has_a_place_already() {
    let folder = folder_of("server-one").await;
    let router = moved_behind(folder.path(), "192.0.2.7");
    let flood = (0..8).map(|n| passed_on(&format!("198.51.100.{n}, 203.0.113.9"), "ein falsches Wort"));
    let (stranger, owner) = tokio::join!(at_once(&router, flood), send(&router, passed_on("203.0.113.10", WORD)));
    assert_eq!((stranger, owner.0), ((1, 7), StatusCode::OK));
}

#[tokio::test(start_paused = true)]
async fn an_ipv6_network_has_one_place() {
    let folder = folder_of("server-one").await;
    let router = moved(folder.path());
    let flood = (1..=8).map(|n| a_try_from([0x2001, 0xdb8, 1, 2, 0, 0, 0, n], "ein falsches Wort"));
    let (stranger, owner) = tokio::join!(at_once(&router, flood), send(&router, a_try_from([0x2001, 0xdb8, 1, 3, 0, 0, 0, 1], WORD)));
    assert_eq!((stranger, owner.0), ((1, 7), StatusCode::OK));
}

#[tokio::test(start_paused = true)]
async fn whoever_keeps_sending_wrong_secrets_has_to_wait() {
    let folder = folder_of("server-one").await;
    let router = moved(folder.path());
    for n in 1..=5 {
        let guess = a_try_from([0x2001, 0xdb8, 1, n, 0, 0, 0, 1], "ein falsches Wort");
        assert_eq!(send(&router, guess).await.0, StatusCode::FORBIDDEN, "{n}");
    }
    let next = router.clone().oneshot(a_try_from([0x2001, 0xdb8, 1, 6, 0, 0, 0, 1], WORD)).await.unwrap();
    assert_eq!((next.status(), next.headers()["retry-after"].to_str().unwrap()), (StatusCode::TOO_MANY_REQUESTS, "1"));
    assert_eq!(send(&router, a_try_from([0x2001, 0xdb8, 2, 1, 0, 0, 0, 1], WORD)).await.0, StatusCode::OK);
}

#[tokio::test(start_paused = true)]
async fn wrong_secrets_through_a_proxy_hold_up_the_others_for_ten_seconds_at_most() {
    let folder = folder_of("server-one").await;
    let router = moved(folder.path());
    for n in 1..=12 {
        while send(&router, passed_on(&format!("198.51.100.{n}"), "ein falsches Wort")).await.0 != StatusCode::FORBIDDEN {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    let next = router.clone().oneshot(passed_on("203.0.113.10", WORD)).await.unwrap();
    assert_eq!(next.status(), StatusCode::TOO_MANY_REQUESTS);
    let wait: u64 = next.headers()["retry-after"].to_str().unwrap().parse().unwrap();
    assert!(wait <= 10, "{wait}");
}

#[tokio::test(start_paused = true)]
async fn strangers_leave_a_place_for_the_home_network() {
    let folder = folder_of("server-one").await;
    let router = moved(folder.path());
    let flood = (1..=8).map(|host| a_try(host, "ein falsches Wort"));
    let (strangers, owner) = tokio::join!(at_once(&router, flood), send(&router, a_try_from([192, 168, 1, 5], WORD)));
    assert_eq!((strangers, owner.0), ((6, 2), StatusCode::OK));
}

#[tokio::test(start_paused = true)]
async fn a_recovery_code_stands_in_for_the_password() {
    let folder = folder_of("server-one").await;
    let code = on(folder.path(), "server-one").new_codes(|code| code.into()).unwrap().remove(0);
    assert_eq!(open_with(&moved(folder.path()), &code).await.0, StatusCode::OK);
    assert_eq!(on(folder.path(), "server-two").state().codes, 4);
}

#[tokio::test]
async fn a_crash_while_a_password_changes_locks_nobody_out() {
    let folder = folder_of("server-one").await;
    let app = start(folder.path(), on(folder.path(), "server-one"));
    keybox::password_coming(&app, NEW_WORD).await.unwrap();
    drop(app);
    let halfway = std::fs::read(folder.path().join("key")).unwrap();
    for (word, there) in [(WORD, "server-two"), (NEW_WORD, "server-three")] {
        std::fs::write(folder.path().join("key"), &halfway).unwrap();
        let keybox = on(folder.path(), there);
        assert!(keybox.unlock(word).unwrap(), "{word}");
        start(folder.path(), keybox);
    }
}

#[tokio::test]
async fn a_first_password_that_never_arrived_asks_for_nothing() {
    let folder = TempDir::new().unwrap();
    let app = start(folder.path(), on(folder.path(), "server-one"));
    keybox::password_coming(&app, WORD).await.unwrap();
    drop(app);
    start(folder.path(), on(folder.path(), "server-one"));
    let state = on(folder.path(), "server-two").state();
    assert!(state.readable && !state.recoverable);
}

#[tokio::test]
async fn the_key_is_readable_again_without_a_password() {
    let folder = folder_of("server-one").await;
    let app = start(folder.path(), on(folder.path(), "server-one"));
    write_down(&app, None);
    keybox::password_gone(&app).await;
    drop(app);
    start(folder.path(), on(folder.path(), "server-two"));
}

#[tokio::test]
async fn the_owner_sees_how_the_key_lies_and_gets_new_codes() {
    let client = Client::on_disk();
    assert_eq!(client.ok("GET", "/encryption", Value::Null).await, json!({ "sealed": false, "readable": true, "codes": 0, "renewed": null }));
    assert_eq!(client.send("POST", "/encryption/codes", Value::Null).await, (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": "password_first" })));

    client.app.keybox.set_password(WORD).unwrap();
    let (status, head, answer) = client.full("POST", "/encryption/codes", "", vec![]).await;
    assert_eq!((status, &head["cache-control"]), (StatusCode::OK, &"no-store".parse().unwrap()));
    assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap()["codes"].as_array().unwrap().len(), 5);
    let seen = client.ok("GET", "/encryption", Value::Null).await;
    assert_eq!((&seen["sealed"], &seen["codes"]), (&json!(true), &json!(5)));
}

#[tokio::test]
async fn a_key_sealed_to_the_disk_with_the_data_is_called_readable() {
    let folder = Arc::new(folder_of("data disk").await);
    let known = Ids { good: vec![], weak: vec!["data disk".into()] };
    let keybox = Arc::new(Keybox::on(&folder.path().join("key"), known).unwrap());
    let app = start(folder.path(), keybox);
    write_down(&app, None);
    let seen = Client::of(app, Some(folder)).ok("GET", "/encryption", Value::Null).await;
    assert_eq!(seen, json!({ "sealed": true, "readable": true, "codes": 0, "renewed": null }));
}

#[tokio::test]
async fn a_partner_learns_nothing_about_the_key() {
    let client = Client::on_disk().begun().await.locked(WORD).await;
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await["code"].clone();
    let kim = client.accept(&code, PARTNERS).await;
    for (method, path) in [("GET", "/encryption"), ("POST", "/encryption/codes")] {
        assert_eq!(kim.raw(method, path, vec![]).await.0, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn a_stolen_folder_opens_with_the_password_set_in_the_app_and_not_without() {
    let client = at_home().await.locked(WORD).await;
    let copy = stolen(&client);
    let keybox = on(copy.path(), "server-two");
    assert!(keybox.state().locked && !keybox.unlock("ein falsches Wort").unwrap());
    assert!(App::unlocked(copy.path(), keybox.clone(), || date(2026, 12, 22)).is_err());
    assert!(keybox.unlock(WORD).unwrap());
    let elsewhere = Client::of(start(copy.path(), keybox), None);
    assert_eq!(elsewhere.sign_in(WORD).await.account("Giro").await["name"], "Giro");
}

#[tokio::test]
async fn a_changed_password_opens_the_key_in_place_of_the_old_one() {
    let client = at_home().await.locked(WORD).await;
    client.change_password(WORD, NEW_WORD).await;
    assert!(opens_with(&client, NEW_WORD) && !opens_with(&client, WORD));
}

#[tokio::test]
async fn a_reset_password_opens_the_key_in_place_of_the_forgotten_one() {
    let console = Console::open();
    let client = at_home().await.locked(WORD).await;
    let guest = client.guest();
    guest.signin("POST", "reset-code", json!({})).await;
    guest.signin("POST", "reset", json!({ "code": console.codes()[0], "password": NEW_WORD })).await;
    assert!(opens_with(&client, NEW_WORD) && !opens_with(&client, WORD));
}

#[tokio::test]
async fn the_password_of_a_partner_never_opens_the_key() {
    let client = at_home().await.locked(WORD).await;
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await["code"].clone();
    let kim = client.accept(&code, PARTNERS).await;
    assert!(!opens_with(&client, PARTNERS));
    kim.change_password(PARTNERS, "kims neues Wort").await;
    client.sign_in("kims neues Wort").await;
    assert!(!opens_with(&client, "kims neues Wort") && opens_with(&client, WORD));
}

#[tokio::test]
async fn without_the_password_the_key_is_readable_again() {
    let client = at_home().await.locked(WORD).await;
    assert!(!client.app.keybox.state().readable);
    client.remove_password(WORD).await;
    let copy = stolen(&client);
    start(copy.path(), on(copy.path(), "server-two"));
}

#[tokio::test]
async fn signing_in_settles_which_password_opens_the_key() {
    let client = at_home().await.locked(WORD).await;
    keybox::password_coming(&client.app, NEW_WORD).await.unwrap();
    assert!(opens_with(&client, NEW_WORD));
    client.sign_in(WORD).await;
    assert!(!opens_with(&client, NEW_WORD) && opens_with(&client, WORD));
}

#[tokio::test]
async fn the_password_stays_when_the_key_cannot_follow() {
    let client = at_home().await.locked(WORD).await;
    let key = client.folder.as_ref().unwrap().path().join("key");
    std::fs::remove_file(&key).unwrap();
    std::fs::create_dir_all(key.join("in the way")).unwrap();
    assert_eq!(client.barred("PUT", "me/password", json!({ "current": WORD, "next": NEW_WORD })).await, (500, "internal".into()));
    client.sign_in(WORD).await;
    assert_eq!(client.guest().barred("POST", "login", json!({ "password": NEW_WORD })).await, (401, "wrongPassword".into()));
}

#[tokio::test]
async fn new_codes_want_a_sign_in_from_moments_ago() {
    let client = at_home().await.locked(WORD).await;
    client.app.db().execute("UPDATE session SET signed_at = '2026-01-01T00:00:00Z'", []).unwrap();
    let again = json!({ "error": "signInAgain", "askPassword": true });
    assert_eq!(client.send("POST", "/encryption/codes", Value::Null).await, (StatusCode::FORBIDDEN, again));
    client.signin("POST", "me/confirm", json!({ "password": WORD })).await;
    assert_eq!(client.ok("POST", "/encryption/codes", Value::Null).await["codes"].as_array().unwrap().len(), 5);
}

#[tokio::test]
async fn new_codes_wait_for_a_password_that_is_being_set() {
    let client = Client::on_disk().begun().await.locked(WORD).await;
    let turn = client.app.sign_in_turn.lock().await;
    let ended = async {
        tokio::task::yield_now().await;
        client.app.db().execute("DELETE FROM session", []).unwrap();
        drop(turn);
    };
    let (answer, ()) = tokio::join!(client.send("POST", "/encryption/codes", Value::Null), ended);
    assert_eq!((answer.0, client.app.keybox.state().codes), (StatusCode::UNAUTHORIZED, 0));
}

#[tokio::test]
async fn the_codes_outlive_a_new_password_until_the_owner_makes_others() {
    let client = at_home().await.locked(WORD).await;
    let codes = async || client.ok("POST", "/encryption/codes", Value::Null).await["codes"][0].as_str().unwrap().to_owned();
    let old = codes().await;
    client.app.db().execute("UPDATE session SET signed_at = '2026-01-01T00:00:00Z'", []).unwrap();
    client.change_password(WORD, NEW_WORD).await;
    assert!(opens_with(&client, &old));
    let lost_on_the_way = codes().await;
    let new = codes().await;
    assert_eq!([&old, &lost_on_the_way, &new].map(|code| opens_with(&client, code)), [false, false, true]);
}

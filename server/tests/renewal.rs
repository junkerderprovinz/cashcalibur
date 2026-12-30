//! A new key for a data folder whose old one somebody may have.

mod common;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::StatusCode;
use cashcalibur::app::App;
use cashcalibur::disk::Space;
use cashcalibur::keybox::{Ids, Keybox};
use cashcalibur::renewal::{settle, swap};
use cashcalibur::secrets::Vault;
use cashcalibur::{db, locked};
use common::Client;
use http_body_util::BodyExt;
use jiff::civil::date;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::time::{sleep, timeout};

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";
const PAPER: &[u8] = b"%PDF-1.7 a paper";
const WORD: &str = "ein langes Wort";
const NEW_WORD: &str = "ein neues Wort";

/// Every column the vault seals, with what tells its rows apart.
const SEALED: [(&str, &str); 5] = [("secret", "value"), ("bank", "access"), ("second_factor", "secret"), ("press", "outcome"), ("consent", "code")];
/// The other columns with bytes, which are random, digests, public or pictures.
const OPEN: [&str; 11] = [
    "consent.secret_hash",
    "consent.state_hash",
    "invitation.code_hash",
    "passkey.credential",
    "person.handle",
    "photo.image",
    "push.browser",
    "push.secret",
    "push.session",
    "recovery_code.mac",
    "session.token_hash",
];

fn on(folder: &Path, machine: &str) -> Arc<Keybox> {
    Arc::new(Keybox::on(&folder.join("key"), Ids { good: vec![machine.to_owned()], weak: vec![] }).unwrap())
}

fn start(folder: &Path) -> App {
    App::unlocked(folder, on(folder, "server-one"), || date(2026, 12, 22)).unwrap()
}

/// A server with something behind everything the vault seals.
struct Home {
    folder: Arc<TempDir>,
    /// The bookings with a receipt.
    receipts: Vec<(String, &'static [u8])>,
    session: String,
    /// The app is still open, so the last changes are in the log of the database.
    _app: App,
}

impl Home {
    async fn new() -> Home {
        let folder = Arc::new(TempDir::new().unwrap());
        let client = Client::of(start(folder.path()), Some(folder.clone())).begun().await.locked(WORD).await;
        let account = client.account("Giro").await["id"].clone();
        let mut receipts = vec![];
        for (name, file) in [("Kamera", PHOTO), ("Fahrrad", PAPER)] {
            let id = client.act(json!({ "do": "addBooking", "account": account, "name": name, "amount": -30000 })).await;
            let id = id.as_str().unwrap().to_owned();
            assert_eq!(client.raw("PUT", &format!("/bookings/{id}/receipt"), file.to_vec()).await.0, StatusCode::OK);
            receipts.push((id, file));
        }
        let (db, seal) = (client.app.db(), |text: &str| client.app.vault.seal(&text).unwrap());
        db.execute("INSERT INTO secret VALUES ('ki', ?)", [seal("secret")]).unwrap();
        db.execute("INSERT INTO bank (name, way, access, due_at) VALUES ('Hausbank', 'enable', ?, '2099-01-01T00:00:00Z')", [seal("bank")]).unwrap();
        db.execute("INSERT INTO bank (name, way) VALUES ('Ohne Zugang', 'enable')", []).unwrap();
        db.execute("INSERT INTO second_factor VALUES (1, ?, 5)", [seal("second_factor")]).unwrap();
        db.execute("INSERT INTO press (person_id, id, outcome) VALUES (1, 'a', ?)", [seal("press")]).unwrap();
        db.execute("INSERT INTO consent (state_hash, person_id, until, code) VALUES (x'01', 1, '2099-01-01', ?)", [seal("consent")]).unwrap();
        db.execute("INSERT INTO consent (state_hash, person_id, until) VALUES (x'02', 1, '2099-01-01')", []).unwrap();
        drop(db);
        client.app.keybox.new_codes(|code| code.into()).unwrap();
        let session = client.cookie("cashcalibur").unwrap();
        Home { folder, receipts, session, _app: client.app }
    }

    /// The folder as a power cut leaves it.
    fn copy(&self) -> TempDir {
        let copy = TempDir::new().unwrap();
        copy_all(self.folder.path(), copy.path());
        copy
    }

    /// Whether everything is there after a start, sealed with the key in use.
    async fn is_whole_in(&self, folder: &Path, what: &str) {
        let app = start(folder);
        for (table, column) in SEALED {
            let sealed = sealed(&app.db(), table, column);
            assert!(!sealed.is_empty(), "{table}");
            let key = Vault::with(app.vault.key);
            assert!(sealed.iter().all(|sealed| key.unseal::<Value>(sealed).is_ok()), "{what}: {table}");
            assert!(sealed.iter().any(|sealed| key.unseal::<Value>(sealed).unwrap() == table), "{what}: {table}");
        }
        let client = Client::of(app, None);
        client.plant("cashcalibur", &self.session);
        assert_eq!(client.bookings().await.len(), 2, "{what}");
        for (id, file) in &self.receipts {
            assert_eq!(client.raw("GET", &format!("/bookings/{id}/receipt"), vec![]).await, (StatusCode::OK, file.to_vec()), "{what}");
        }
    }
}

/// Brings a folder to where a power cut may leave it.
type Crash = dyn Fn(&Path);

fn copy_all(from: &Path, to: &Path) {
    for file in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let to = to.join(file.file_name());
        if file.file_type().unwrap().is_dir() {
            std::fs::create_dir(&to).unwrap();
            copy_all(&file.path(), &to);
        } else {
            std::fs::copy(file.path(), to).unwrap();
        }
    }
}

fn sealed(db: &Connection, table: &str, column: &str) -> Vec<Vec<u8>> {
    let mut read = db.prepare(&format!("SELECT {column} FROM {table} WHERE {column} IS NOT NULL")).unwrap();
    read.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
}

/// The receipts in a folder by name.
fn receipts(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let files = std::fs::read_dir(folder.join("receipts")).unwrap().map(Result::unwrap);
    files.map(|f| (f.file_name().into_string().unwrap(), std::fs::read(f.path()).unwrap())).collect()
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_start_finishes_a_new_key_or_goes_on_with_the_old_one() {
    let home = Home::new().await;
    let steps: [(&str, bool, &Crash); 7] = [
        ("nothing", false, &|_| {}),
        ("the key is ready", false, &|folder| on(folder, "server-one").prepare(WORD).unwrap()),
        ("half a copy", false, &|folder| {
            on(folder, "server-one").prepare(WORD).unwrap();
            for name in ["cashcalibur.db.next", "cashcalibur.db.next-journal"] {
                std::fs::write(folder.join(name), "half").unwrap();
            }
        }),
        ("the copy has taken over", true, &|folder| {
            let keybox = on(folder, "server-one");
            keybox.prepare(WORD).unwrap();
            swap(folder, &keybox).unwrap();
        }),
        ("the key has taken over", true, &|folder| {
            let keybox = on(folder, "server-one");
            keybox.prepare(WORD).unwrap();
            swap(folder, &keybox).unwrap();
            keybox.take_over().unwrap();
        }),
        ("one receipt has the new key", true, &|folder| {
            let keybox = on(folder, "server-one");
            keybox.prepare(WORD).unwrap();
            swap(folder, &keybox).unwrap();
            keybox.take_over().unwrap();
            let vault = Vault::with(keybox.key("vault").unwrap()).or(keybox.older("vault"));
            let (name, sealed) = receipts(folder).remove(0);
            let again = vault.seal_bytes(&vault.unseal_bytes(&sealed, name.as_bytes()).unwrap(), name.as_bytes()).unwrap();
            std::fs::write(folder.join("receipts").join(&name), again).unwrap();
            std::fs::write(folder.join("receipts/next"), "half").unwrap();
        }),
        ("everything", true, &|folder| {
            let keybox = on(folder, "server-one");
            keybox.prepare(WORD).unwrap();
            swap(folder, &keybox).unwrap();
            settle(folder, &keybox).unwrap();
        }),
    ];
    for (what, renewed, stop) in steps {
        let folder = home.copy();
        let old = on(folder.path(), "server-one").key("vault");
        stop(folder.path());
        for _ in 0..2 {
            home.is_whole_in(folder.path(), what).await;
            let keybox = on(folder.path(), "server-one");
            assert_eq!(keybox.key("vault") != old, renewed, "{what}");
            assert!(!keybox.is_prepared() && keybox.older("vault").is_none(), "{what}");
            assert_eq!(keybox.renewed().is_some(), renewed, "{what}");
            assert_eq!(names(folder.path()), ["backups", "cashcalibur.db", "key", "receipts"], "{what}");
            let vault = Vault::with(keybox.key("vault").unwrap());
            assert!(receipts(folder.path()).iter().all(|(name, file)| vault.unseal_bytes(file, name.as_bytes()).is_ok()));
        }
    }
}

#[tokio::test]
async fn an_old_key_opens_nothing_any_more() {
    let home = Home::new().await;
    let folder = home.copy();
    let keybox = on(folder.path(), "server-one");
    let (database, vault) = (keybox.key("database").unwrap(), Vault::with(keybox.key("vault").unwrap()));
    keybox.prepare(WORD).unwrap();
    swap(folder.path(), &keybox).unwrap();
    settle(folder.path(), &keybox).unwrap();

    let path = folder.path().join("cashcalibur.db");
    assert!(!db::opens(&path, &database).unwrap());
    let new = db::keyed(&path, &keybox.key("database").unwrap()).unwrap();
    for (table, column) in SEALED {
        assert!(sealed(&new, table, column).iter().all(|sealed| vault.unseal::<Value>(sealed).is_err()), "{table}");
    }
    let receipts = receipts(folder.path());
    assert!(receipts.len() == 2 && receipts.iter().all(|(name, sealed)| vault.unseal_bytes(sealed, name.as_bytes()).is_err()));
}

/// Whoever adds a column with bytes has to say whether a new key concerns it.
#[test]
fn every_column_with_bytes_is_either_sealed_or_open() {
    let app = App::in_memory(|| date(2026, 12, 22)).unwrap();
    let db = app.db();
    let sql = "SELECT t.name || '.' || c.name FROM main.sqlite_schema t JOIN pragma_table_info(t.name) c WHERE t.type = 'table' AND c.type = 'BLOB' ORDER BY 1";
    let mut read = db.prepare(sql).unwrap();
    let found: Vec<String> = read.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    let mut known: Vec<String> = SEALED.iter().map(|(table, column)| format!("{table}.{column}")).chain(OPEN.map(str::to_owned)).collect();
    known.sort();
    assert_eq!(found, known);
}

#[tokio::test]
async fn a_database_somebody_still_uses_keeps_its_key() {
    let home = Home::new().await;
    let folder = home.copy();
    let keybox = on(folder.path(), "server-one");
    let used = db::open(&folder.path().join("cashcalibur.db"), &keybox.key("database").unwrap()).unwrap();
    used.execute("UPDATE clock SET rev = rev + 1", params![]).unwrap();
    keybox.prepare(WORD).unwrap();
    assert!(swap(folder.path(), &keybox).is_err());
    used.execute("INSERT INTO account (name) VALUES ('Sparschwein')", []).unwrap();
    drop(used);
    home.is_whole_in(folder.path(), "still in use").await;
    let found: i64 = start(folder.path()).db().query_row("SELECT count(*) FROM account WHERE name = 'Sparschwein'", [], |r| r.get(0)).unwrap();
    assert_eq!(found, 1);
    assert!(on(folder.path(), "server-one").renewed().is_none());
}

#[tokio::test]
async fn a_receipt_that_cannot_be_written_opens_until_it_can() {
    let home = Home::new().await;
    let folder = home.copy();
    let keybox = on(folder.path(), "server-one");
    keybox.prepare(WORD).unwrap();
    swap(folder.path(), &keybox).unwrap();
    let blocked = folder.path().join("receipts/next");
    std::fs::create_dir(&blocked).unwrap();
    home.is_whole_in(folder.path(), "blocked").await;
    assert!(on(folder.path(), "server-one").older("vault").is_some());
    std::fs::remove_dir(&blocked).unwrap();
    home.is_whole_in(folder.path(), "free again").await;
    assert!(on(folder.path(), "server-one").older("vault").is_none());
}

#[tokio::test]
async fn a_receipt_no_key_opens_holds_nothing_up() {
    let home = Home::new().await;
    let folder = home.copy();
    let broken = folder.path().join("receipts").join(format!("{}.jpg", "a".repeat(32)));
    std::fs::write(&broken, "nothing that was ever sealed").unwrap();
    let keybox = on(folder.path(), "server-one");
    keybox.prepare(WORD).unwrap();
    swap(folder.path(), &keybox).unwrap();
    settle(folder.path(), &keybox).unwrap();
    assert_eq!(std::fs::read(&broken).unwrap(), b"nothing that was ever sealed");
    assert!(keybox.older("vault").is_none());
    home.is_whole_in(folder.path(), "broken").await;
}

#[tokio::test]
async fn a_key_that_fits_no_database_changes_nothing() {
    let home = Home::new().await;
    let folder = home.copy();
    on(folder.path(), "server-one").prepare(WORD).unwrap();
    let path = folder.path().join("cashcalibur.db");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[..4096].fill(7);
    std::fs::write(&path, &bytes).unwrap();
    let key = std::fs::read(folder.path().join("key")).unwrap();
    assert!(App::unlocked(folder.path(), on(folder.path(), "server-one"), || date(2026, 12, 22)).is_err());
    assert_eq!(std::fs::read(folder.path().join("key")).unwrap(), key);
}

/// A server behind its door, as `main` starts it, and the app that is open there.
struct Server {
    client: Client,
    open: Arc<Mutex<Option<App>>>,
}

impl Server {
    /// With a password, which a new one has just replaced.
    async fn new() -> Server {
        let server = Server::on_a_disk(|| Space { free: 1 << 40, whole: 1 << 41 }).await;
        server.client.change_password(WORD, NEW_WORD).await;
        server
    }

    async fn on_a_disk(space: fn() -> Space) -> Server {
        let folder = Arc::new(TempDir::new().unwrap());
        let (dir, keybox, open) = (folder.path().to_owned(), on(folder.path(), "server-one"), Arc::new(Mutex::new(None)));
        let router = locked::router(keybox.clone(), "", {
            let open = open.clone();
            move || {
                let app = App::unlocked(&dir, keybox.clone(), || date(2026, 12, 22))?.on_a_disk(space);
                *open.lock().unwrap() = Some(app.clone());
                Ok(app)
            }
        });
        let client = Client::through(router.unwrap(), folder).begun().await.locked(WORD).await;
        Server { client, open }
    }

    fn path(&self) -> &Path {
        self.client.folder.as_ref().unwrap().path()
    }

    fn app(&self) -> App {
        self.open.lock().unwrap().clone().unwrap()
    }

    /// Lets go of the app, which a server does not hold on to.
    fn let_go(&self) {
        *self.open.lock().unwrap() = None;
    }

    async fn renew(&self, password: &str) -> (StatusCode, Value) {
        self.client.send("POST", "/encryption/renew", json!({ "password": password, "old": WORD })).await
    }

    async fn is_away(&self) -> bool {
        self.client.ok("GET", "/session", Value::Null).await["renewing"] == true
    }

    async fn comes_back(&self) {
        let back = async {
            while self.is_away().await {
                sleep(Duration::from_millis(20)).await;
            }
        };
        timeout(Duration::from_secs(600), back).await.expect("the app stays away");
    }

    async fn renewed(&self) -> bool {
        !self.client.ok("GET", "/encryption", Value::Null).await["renewed"].is_null()
    }
}

#[tokio::test]
async fn the_owner_has_everything_sealed_with_a_new_key() {
    let server = Server::new().await;
    let stolen = TempDir::new().unwrap();
    std::fs::copy(server.path().join("key"), stolen.path().join("key")).unwrap();
    server.client.ok("POST", "/encryption/codes", Value::Null).await;

    assert_eq!(server.renew(NEW_WORD).await, (StatusCode::OK, json!({})));
    let closed = server.client.send("GET", "/state", Value::Null).await;
    assert_eq!(closed, (StatusCode::SERVICE_UNAVAILABLE, json!({ "error": "renewing" })));
    assert_eq!(server.client.ok("GET", "/session", Value::Null).await, json!({ "fresh": false, "locked": true, "signedIn": false, "renewing": true }));
    server.let_go();
    server.comes_back().await;

    assert_eq!(server.client.account("Giro").await["name"], "Giro");
    let seen = server.client.ok("GET", "/encryption", Value::Null).await;
    assert!(seen["codes"] == 0 && seen["sealed"] == true && !seen["renewed"].is_null(), "{seen}");
    assert_eq!(server.client.ok("POST", "/encryption/codes", Value::Null).await["codes"].as_array().unwrap().len(), 5);
    let old = on(stolen.path(), "server-one").key("database").unwrap();
    assert!(!db::opens(&server.path().join("cashcalibur.db"), &old).unwrap());
    server.client.sign_in(NEW_WORD).await;
}

#[tokio::test]
async fn an_everyday_change_of_the_password_writes_nothing_again() {
    let server = Server::new().await;
    let key = server.app().keybox.key("database");
    server.client.change_password(NEW_WORD, WORD).await;
    assert!(server.app().keybox.key("database") == key && !server.app().keybox.is_prepared());
    assert!(!server.renewed().await && !server.is_away().await);
}

#[tokio::test]
async fn open_pages_and_downloads_do_not_keep_the_app() {
    let server = Server::new().await;
    server.client.ok("POST", "/backups", Value::Null).await;
    let (news, table) = (server.client.opened("/events").await, server.client.opened("/export.csv").await);
    server.let_go();
    assert_eq!(server.renew(NEW_WORD).await.0, StatusCode::OK);
    let ends = [news, table].map(|answer| tokio::spawn(answer.into_body().collect()));
    server.comes_back().await;
    assert!(server.renewed().await);
    for end in ends {
        let _ = end.await.unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn an_app_that_somebody_keeps_goes_on_with_the_old_key() {
    let server = Server::new().await;
    let (kept, key) = (server.app(), server.app().keybox.key("database"));
    assert_eq!(server.renew(NEW_WORD).await.0, StatusCode::OK);
    server.comes_back().await;
    assert!(!server.renewed().await);
    assert_eq!(server.app().keybox.key("database"), key);
    assert!(!server.app().keybox.is_prepared());
    drop(kept);
}

#[tokio::test]
async fn a_new_key_takes_the_owner_and_the_password() {
    let server = Server::new().await;
    let guest = server.client.invites("Mara", &["Giro"]).await;
    let ask = json!({ "password": NEW_WORD, "old": WORD });
    assert_eq!(guest.send("POST", "/encryption/renew", ask.clone()).await, (StatusCode::FORBIDDEN, json!({ "error": "owner_only" })));
    assert_eq!(server.client.guest().send("POST", "/encryption/renew", ask).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(server.renew(WORD).await, (StatusCode::UNAUTHORIZED, json!({ "error": "wrongPassword" })));
    server.app().db().execute("UPDATE session SET signed_at = '2020-01-01T00:00:00Z'", []).unwrap();
    assert_eq!(server.renew(NEW_WORD).await.1["error"], "signInAgain");
    assert!(!server.app().keybox.is_prepared() && !server.is_away().await);
}

#[tokio::test]
async fn a_full_disk_changes_nothing() {
    let server = Server::on_a_disk(|| Space { free: 17 << 20, whole: 200 << 20 }).await;
    server.app().db().execute("INSERT INTO setting VALUES ('large', json_quote(hex(zeroblob(2000000))))", []).unwrap();
    server.app().db().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).unwrap();
    assert_eq!(server.renew(WORD).await, (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": "disk_full" })));
    assert!(!server.app().keybox.is_prepared() && !server.is_away().await);
}

/// The code a backup is turned down with, or none.
async fn opens(file: &[u8], password: &str) -> Value {
    Client::on_disk().upload("/backups/restore", &[("password", password)], file).await.1["error"].clone()
}

#[tokio::test]
async fn the_old_password_opens_no_backup_in_the_folder() {
    let server = Server::on_a_disk(|| Space { free: 1 << 40, whole: 1 << 41 }).await;
    let client = &server.client;
    let mut made = vec![];
    for (password, next) in [(WORD, "ein drittes Wort"), ("ein drittes Wort", WORD), (WORD, NEW_WORD)] {
        made.push(client.ok("POST", "/backups", Value::Null).await["name"].as_str().unwrap().to_owned());
        client.change_password(password, next).await;
    }
    assert_eq!(server.renew(NEW_WORD).await.0, StatusCode::OK);
    server.let_go();
    server.comes_back().await;

    let kept = client.ok("GET", "/backups", Value::Null).await["list"].as_array().unwrap().len();
    assert_eq!(kept, 4, "and the one from before the new key");
    let file = |at: usize| std::fs::read(server.path().join("backups").join(&made[at])).unwrap();
    for at in [0, 2] {
        assert_eq!(opens(&file(at), WORD).await, "wrong_password");
        assert_eq!(opens(&file(at), NEW_WORD).await, Value::Null);
    }
    assert_eq!(opens(&file(1), "ein drittes Wort").await, Value::Null, "one that somebody else cannot know stays as it is");
}

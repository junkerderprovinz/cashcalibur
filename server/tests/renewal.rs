//! A new key for a data folder whose old one somebody may have.

mod common;

use std::path::Path;
use std::sync::Arc;

use axum::http::StatusCode;
use coinrealm::app::App;
use coinrealm::db;
use coinrealm::keybox::{Ids, Keybox};
use coinrealm::renewal::{settle, swap};
use coinrealm::secrets::Vault;
use common::Client;
use jiff::civil::date;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use tempfile::TempDir;

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";
const PAPER: &[u8] = b"%PDF-1.7 a paper";
const WORD: &str = "ein langes Wort";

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
        client.app.keybox.new_codes().unwrap();
        let session = client.cookie("coinrealm").unwrap();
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
        client.plant("coinrealm", &self.session);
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
            for name in ["coinrealm.db.next", "coinrealm.db.next-journal"] {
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
            assert_eq!(names(folder.path()), ["backups", "coinrealm.db", "key", "receipts"], "{what}");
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

    let path = folder.path().join("coinrealm.db");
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
    let used = db::open(&folder.path().join("coinrealm.db"), &keybox.key("database").unwrap()).unwrap();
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
    let path = folder.path().join("coinrealm.db");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[..4096].fill(7);
    std::fs::write(&path, &bytes).unwrap();
    let key = std::fs::read(folder.path().join("key")).unwrap();
    assert!(App::unlocked(folder.path(), on(folder.path(), "server-one"), || date(2026, 12, 22)).is_err());
    assert_eq!(std::fs::read(folder.path().join("key")).unwrap(), key);
}

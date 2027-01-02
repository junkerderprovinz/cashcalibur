//! What the app says about itself.

use std::collections::BTreeMap;
use std::fmt::Write;

use axum::Json;
use axum::extract::{Extension, State};
use jiff::Timestamp;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::app::App;
use crate::auth::Who;
use crate::error::Result;
use crate::{log, outside, people, settings};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/junkerderprovinz/cashcalibur/releases/latest";
/// The setting that holds the newest release somebody looked for.
const SEEN: &str = "release";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    version: &'static str,
    parts: BTreeMap<&'static str, String>,
    #[serde(flatten)]
    seen: Option<Seen>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Seen {
    newest: String,
    checked_at: Timestamp,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

pub async fn version(State(app): State<App>) -> Result<Json<Version>> {
    known(&app.db())
}

/// Asks GitHub, which happens only when somebody wants to know.
pub async fn look(State(app): State<App>) -> Result<Json<Version>> {
    let release: Release = outside::json(app.outside.get(LATEST)).await?;
    let newest = release.tag_name.trim_start_matches('v').to_owned();
    let db = app.db();
    settings::write(&db, SEEN, &Seen { newest, checked_at: Timestamp::now() })?;
    known(&db)
}

fn known(db: &Connection) -> Result<Json<Version>> {
    Ok(Json(Version { version: VERSION, parts: parts(db)?, seen: settings::read(db, SEEN)? }))
}

/// What keeps and encrypts the data, each with its version.
fn parts(db: &Connection) -> Result<BTreeMap<&'static str, String>> {
    // It answers with the edition behind the number, as in `4.10.0 community`.
    let cipher: String = db.query_row("PRAGMA cipher_version", [], |r| r.get(0))?;
    Ok(BTreeMap::from([
        ("Argon2", env!("ARGON2_VERSION").into()),
        ("aws-lc-rs", env!("AWS_LC_RS_VERSION").into()),
        ("ChaCha20-Poly1305", env!("CHACHA20POLY1305_VERSION").into()),
        ("SQLCipher", cipher.split(' ').next().unwrap_or_default().into()),
        ("SQLite", rusqlite::version().into()),
    ]))
}

/// What helps to find a mistake, without amounts, names or access data.
pub async fn report(State(app): State<App>, Extension(who): Extension<Who>) -> Result<Json<String>> {
    who.must_own()?;
    let db = app.read(&who)?;
    let mut text = format!("CashCalibur {VERSION}\n");
    for (part, version) in parts(&db)? {
        writeln!(text, "{part} {version}")?;
    }
    writeln!(text, "{} {}\n", std::env::consts::OS, std::env::consts::ARCH)?;
    for table in ["account", "booking", "contract", "category", "rule", "goal", "loan", "project"] {
        let count: i64 = db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?;
        writeln!(text, "{table}: {count}")?;
    }
    let mut banks =
        db.prepare("SELECT way, coalesce(trouble, 'ok'), coalesce(synced_at, 'never') FROM bank WHERE holder = (SELECT person_id FROM temp.me) ORDER BY id")?;
    let mut rows = banks.query([])?;
    while let Some(r) = rows.next()? {
        writeln!(text, "{}: {}, fetched {}", r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)?;
    }
    let mut ki = people::ki(&db, &who)?;
    ki.remove("address");
    let mut prefs = people::prefs(&db, &who)?;
    prefs.retain(|key, _| ["cards", "hidden", "dense", "settings", "notify"].contains(&key.as_str()));
    writeln!(text, "\nassistant: {}", Value::from(ki))?;
    writeln!(text, "preferences: {}", Value::from(Map::from_iter(prefs)))?;
    write!(text, "\n{}", log::latest())?;
    Ok(Json(text))
}

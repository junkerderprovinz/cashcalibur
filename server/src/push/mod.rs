//! Messages to the phones and browsers that asked for them.

mod news;
mod seal;

use axum::Json;
use axum::extract::{Extension, State};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use futures_util::future::join_all;
use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use reqwest::{StatusCode, Url};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::{Duration, Instant};

use crate::app::App;
use crate::auth::{Caller, Who, password_set};
use crate::calendar::days_later;
use crate::error::{Error, Result};
use crate::outside::public;
use news::News;
use seal::Identity;

/// The secret this server signs its messages with.
pub const KEY: &str = "push_key";

/// Nobody wants to be woken up by a price.
const AWAKE: std::ops::Range<i8> = 8..21;
/// Long enough that no event comes up again after it was forgotten.
const REMEMBER: i32 = 800;
const KEEP_FOR: &str = "86400";
/// Devices of one person. A browser that subscribes anew leaves its old address
/// behind.
const MOST_DEVICES: usize = 20;
/// How long the news of one person may take before the next one has their turn.
const LONGEST: Duration = Duration::from_secs(60);

fn identity(app: &App) -> Result<Identity> {
    let db = app.db();
    if let Some(known) = app.vault.read(&db, KEY)? {
        return Ok(known);
    }
    let new = Identity::new()?;
    app.vault.write(&db, KEY, &new)?;
    Ok(new)
}

pub async fn key(State(app): State<App>) -> Result<Json<Value>> {
    Ok(Json(json!({ "key": identity(&app)?.public()? })))
}

/// As `PushSubscription.toJSON()` in a browser gives it.
#[derive(Deserialize)]
pub struct Subscription {
    endpoint: String,
    keys: Keys,
}

#[derive(Deserialize)]
struct Keys {
    p256dh: String,
    auth: String,
}

pub async fn subscribe(State(app): State<App>, Extension(who): Extension<Who>, caller: Caller, Json(new): Json<Subscription>) -> Result<Json<Value>> {
    let part = |text: &str| BASE64.decode(text.trim_end_matches('=')).map_err(|_| Error::Invalid("subscription_unclear"));
    let (browser, secret) = (part(&new.keys.p256dh)?, part(&new.keys.auth)?);
    let shaped = browser.len() == 65 && browser[0] == 4 && secret.len() == 16;
    if !shaped || seal::encrypt(b"", &browser, &secret).is_err() || public(&new.endpoint).is_err() {
        return Err(Error::Invalid("subscription_unclear"));
    }
    let db = app.db();
    let session: Option<Vec<u8>> = db.query_row("SELECT token_hash FROM session WHERE token_hash = ?", [caller.session()], |r| r.get(0)).optional()?;
    if session.is_none() && password_set(&db)? {
        return Err(Error::SignedOut);
    }
    let sql = "INSERT OR REPLACE INTO push (endpoint, person_id, session, browser, secret) VALUES (?, ?, ?, ?, ?)";
    db.execute(sql, params![new.endpoint, who.person, session, browser, secret])?;
    let newest = "SELECT rowid FROM push WHERE person_id = ?1 ORDER BY rowid DESC LIMIT ?2";
    db.execute(&format!("DELETE FROM push WHERE person_id = ?1 AND rowid NOT IN ({newest})"), params![who.person, MOST_DEVICES as i64])?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct Gone {
    endpoint: String,
}

pub async fn unsubscribe(State(app): State<App>, Extension(who): Extension<Who>, Json(gone): Json<Gone>) -> Result<Json<Value>> {
    app.read(&who)?.execute("DELETE FROM push WHERE endpoint = ? AND person_id = ?", params![gone.endpoint, who.person])?;
    Ok(Json(json!({})))
}

/// What goes to a device, which makes a sentence of it.
#[derive(Serialize)]
struct Message<'a> {
    code: &'a str,
    /// Two messages with the same tag are one.
    tag: &'a str,
    values: &'a Value,
}

struct Device {
    endpoint: String,
    browser: Vec<u8>,
    secret: Vec<u8>,
}

impl News {
    fn message(&self) -> Message<'_> {
        Message { code: self.code, tag: &self.key, values: &self.values }
    }
}

/// The news for an app that asks for them itself and remembers what it has shown.
pub async fn news(State(app): State<App>, Extension(who): Extension<Who>) -> Result<Json<Value>> {
    let list = news::of(&*app.read(&who)?, &who, app.today())?;
    Ok(Json(json!(list.iter().map(News::message).collect::<Vec<_>>())))
}

/// Tells everybody what has happened to their money, each thing once.
pub async fn tell(app: &App, now: DateTime) -> Result {
    if !AWAKE.contains(&now.hour()) {
        return Ok(());
    }
    let people = {
        let db = app.db();
        db.execute("DELETE FROM told WHERE day < ?", [days_later(now.date(), -REMEMBER)])?;
        let mut read = db.prepare("SELECT DISTINCT person_id FROM push ORDER BY person_id")?;
        let people = read.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        people.into_iter().map(|person| Who::of(&db, person)).collect::<Result<Vec<_>>>()?
    };
    for who in people {
        if let Err(e) = tell_one(app, &who, now.date()).await {
            tracing::warn!("tell person {} the news: {}", who.person, e.code());
        }
    }
    Ok(())
}

/// What does not fit into the time comes up again in the next round.
async fn tell_one(app: &App, who: &Who, today: Date) -> Result {
    let list = news::untold(&*app.read(who)?, who, today)?;
    let start = Instant::now();
    for news in list {
        if start.elapsed() > LONGEST {
            break;
        }
        if deliver(app, who, &news).await? {
            app.db().execute("INSERT OR IGNORE INTO told SELECT id, ?, ? FROM person WHERE id = ?", params![news.key, today, who.person])?;
        }
    }
    Ok(())
}

/// Sends a message to every device of a person and says whether one took it.
async fn deliver(app: &App, who: &Who, news: &News) -> Result<bool> {
    let identity = identity(app)?;
    let message = serde_json::to_vec(&news.message())?;
    let devices = devices(&app.db(), who)?;
    let sent = join_all(devices.iter().map(|device| send(app, &identity, &message, device))).await;
    let arrived = |sent: Result<bool>| {
        sent.unwrap_or_else(|e| {
            tracing::warn!("send to a device of person {}: {}", who.person, e.code());
            false
        })
    };
    Ok(sent.into_iter().map(arrived).filter(|took| *took).count() > 0)
}

async fn send(app: &App, identity: &Identity, message: &[u8], device: &Device) -> Result<bool> {
    let service = Url::parse(&device.endpoint)?.origin().ascii_serialization();
    let request = app.outside.push(&device.endpoint).header("content-encoding", "aes128gcm").header("content-type", "application/octet-stream");
    let request = request.header("ttl", KEEP_FOR).header("authorization", identity.sign(&service, Timestamp::now())?);
    match request.body(seal::encrypt(message, &device.browser, &device.secret)?).send().await.map(|r| r.status()) {
        Ok(status) if status.is_success() => return Ok(true),
        Ok(StatusCode::NOT_FOUND | StatusCode::GONE) => {
            app.db().execute("DELETE FROM push WHERE endpoint = ?", [&device.endpoint])?;
        }
        Ok(status) => tracing::warn!("{service} answered {status}"),
        Err(e) => tracing::warn!("{}", e.without_url()),
    }
    Ok(false)
}

fn devices(db: &Connection, who: &Who) -> Result<Vec<Device>> {
    let mut read = db.prepare("SELECT endpoint, browser, secret FROM push WHERE person_id = ?")?;
    let list = read.query_map([who.person], |r| Ok(Device { endpoint: r.get(0)?, browser: r.get(1)?, secret: r.get(2)? }))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

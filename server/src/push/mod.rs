//! Messages to the phones and browsers that asked for them.

mod news;
mod seal;

use axum::Json;
use axum::extract::{Extension, State};
use axum::http::HeaderMap;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use jiff::Timestamp;
use jiff::civil::DateTime;
use reqwest::{StatusCode, Url};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::App;
use crate::auth::{self, Who};
use crate::calendar::days_later;
use crate::error::{Error, Result};
use news::News;
use seal::Identity;

/// The secret this server signs its messages with.
pub const KEY: &str = "push_key";

/// Nobody wants to be woken up by a price.
const AWAKE: std::ops::Range<i8> = 8..21;
/// Long enough that no event comes up again after it was forgotten.
const REMEMBER: i32 = 800;
const KEEP_FOR: &str = "86400";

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

pub async fn subscribe(State(app): State<App>, Extension(who): Extension<Who>, headers: HeaderMap, Json(new): Json<Subscription>) -> Result<Json<Value>> {
    let part = |text: &str| BASE64.decode(text.trim_end_matches('=')).map_err(|_| Error::Invalid("subscription_unclear"));
    let (browser, secret) = (part(&new.keys.p256dh)?, part(&new.keys.auth)?);
    if browser.len() != 65 || browser[0] != 4 || secret.len() != 16 || !outside_address(&new.endpoint) {
        return Err(Error::Invalid("subscription_unclear"));
    }
    let db = app.db();
    let sql = "INSERT OR REPLACE INTO push (endpoint, person_id, session, browser, secret)
               VALUES (?1, ?2, (SELECT token_hash FROM session WHERE token_hash = ?3), ?4, ?5)";
    db.execute(sql, params![new.endpoint, who.person, auth::session(&headers), browser, secret])?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct Gone {
    endpoint: String,
}

pub async fn unsubscribe(State(app): State<App>, Extension(who): Extension<Who>, Json(gone): Json<Gone>) -> Result<Json<Value>> {
    app.db().execute("DELETE FROM push WHERE endpoint = ? AND person_id = ?", params![gone.endpoint, who.person])?;
    Ok(Json(json!({})))
}

/// The address comes from a client and is asked by the server, so it must not
/// lead into the network the server stands in. Names are checked again when
/// they are looked up.
fn outside_address(text: &str) -> bool {
    let Ok(url) = Url::parse(text) else { return false };
    let Some(host) = url.domain() else { return false };
    let inside = ["localhost", "local", "internal", "lan", "home", "arpa"];
    let known = host.rsplit_once('.').is_some_and(|(_, end)| !end.is_empty() && !inside.contains(&end));
    url.scheme() == "https" && known && url.username().is_empty() && url.password().is_none() && url.port().is_none()
}

/// What goes to a device. The service worker makes a sentence of it.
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

/// Tells everybody what has happened to their money, each thing once.
pub async fn tell(app: &App, now: DateTime) -> Result {
    if !AWAKE.contains(&now.hour()) {
        return Ok(());
    }
    let people = {
        let db = app.db();
        db.execute("DELETE FROM told WHERE day < ?", [days_later(now.date(), -REMEMBER)])?;
        let mut read = db.prepare("SELECT id, name, owner FROM person WHERE id IN (SELECT person_id FROM push) ORDER BY id")?;
        read.query_map([], |r| Ok(Who { person: r.get(0)?, name: r.get(1)?, owner: r.get(2)? }))?.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for who in people {
        let list = news::of(&*app.read(&who)?, &who, now.date())?;
        for news in list {
            if deliver(app, &who, &news).await? {
                app.db().execute("INSERT OR IGNORE INTO told SELECT id, ?, ? FROM person WHERE id = ?", params![news.key, now.date(), who.person])?;
            }
        }
    }
    Ok(())
}

/// Sends a message to every device of a person and says whether one took it.
async fn deliver(app: &App, who: &Who, news: &News) -> Result<bool> {
    let identity = identity(app)?;
    let message = serde_json::to_vec(&Message { code: news.code, tag: &news.key, values: &news.values })?;
    let mut arrived = false;
    let devices = devices(&app.db(), who)?;
    for device in devices {
        let service = Url::parse(&device.endpoint)?.origin().ascii_serialization();
        let request = app.outside.push(&device.endpoint).header("content-encoding", "aes128gcm").header("content-type", "application/octet-stream");
        let request = request.header("ttl", KEEP_FOR).header("authorization", identity.sign(&service, Timestamp::now())?);
        match request.body(seal::encrypt(&message, &device.browser, &device.secret)?).send().await.map(|r| r.status()) {
            Ok(status) if status.is_success() => arrived = true,
            Ok(StatusCode::NOT_FOUND | StatusCode::GONE) => {
                app.db().execute("DELETE FROM push WHERE endpoint = ?", [&device.endpoint])?;
            }
            Ok(status) => tracing::warn!("{service} answered {status}"),
            Err(e) => tracing::warn!("{}", e.without_url()),
        }
    }
    Ok(arrived)
}

fn devices(db: &Connection, who: &Who) -> Result<Vec<Device>> {
    let mut read = db.prepare("SELECT endpoint, browser, secret FROM push WHERE person_id = ?")?;
    let list = read.query_map([who.person], |r| Ok(Device { endpoint: r.get(0)?, browser: r.get(1)?, secret: r.get(2)? }))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_on_the_internet() {
        assert!(outside_address("https://updates.push.services.mozilla.com/wpush/v2/abc"));
        for wrong in [
            "http://push.example.org/a",
            "https://127.0.0.1/a",
            "https://[::1]/a",
            "https://0x7f000001/a",
            "https://localhost/a",
            "https://router/a",
            "https://nas.local/a",
            "https://push.example.org:8080/a",
            "https://user@push.example.org/a",
            "push.example.org",
        ] {
            assert!(!outside_address(wrong), "{wrong}");
        }
    }
}

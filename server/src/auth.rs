use std::net::IpAddr;
use std::time::Duration;

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum::Json;
use axum::extract::{Extension, Request, State};
use axum::http::uri::Authority;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{AppendHeaders, IntoResponse, Response};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::app::App;
use crate::backups;
use crate::calendar::days_later;
use crate::error::{Error, Result};
use crate::outside::inside;
use crate::secrets::random;

const COOKIE: &str = "cointriumph";
const SHORTEST: usize = 8;
const INVITATION_DAYS: i32 = 7;

/// The person behind a request.
#[derive(Debug, Clone)]
pub struct Who {
    pub person: i64,
    pub name: String,
    pub owner: bool,
}

impl Who {
    /// Stands for the app itself, as in a scheduled fetch.
    pub fn owner() -> Who {
        Who { person: 1, name: String::new(), owner: true }
    }

    pub fn must_own(&self) -> Result {
        if self.owner { Ok(()) } else { Err(Error::OwnerOnly) }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Nothing has been set up yet.
    fresh: bool,
    locked: bool,
    signed_in: bool,
}

pub async fn status(State(app): State<App>, headers: HeaderMap) -> Result<Json<Status>> {
    let db = app.db();
    Ok(Json(Status {
        fresh: !db.query_row("SELECT EXISTS (SELECT 1 FROM category)", [], |r| r.get(0))?,
        locked: password_set(&db)?,
        signed_in: who(&app, &db, &headers)?.is_some(),
    }))
}

#[derive(Deserialize)]
pub struct SignIn {
    password: String,
    #[serde(default)]
    device: String,
}

/// The password alone tells who is signing in.
pub async fn sign_in(State(app): State<App>, headers: HeaderMap, Json(try_): Json<SignIn>) -> Result<Response> {
    let _turn = app.sign_in_turn.lock().await;
    let people = {
        let db = app.db();
        let mut read = db.prepare("SELECT id, password FROM person WHERE password IS NOT NULL ORDER BY id")?;
        read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(i64, String)>>>()?
    };
    for (person, hash) in people {
        if matches(&try_.password, hash).await? {
            return enter(&app.db(), person, &try_.device, &headers);
        }
    }
    tokio::time::sleep(Duration::from_millis(700)).await;
    Err(Error::Invalid("wrong_password"))
}

pub async fn sign_out(State(app): State<App>, headers: HeaderMap) -> Result<Response> {
    if let Some(token) = token(&headers) {
        app.db().execute("DELETE FROM session WHERE token_hash = ?", [digest(token)])?;
    }
    let gone = format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0");
    Ok((StatusCode::NO_CONTENT, AppendHeaders([(header::SET_COOKIE, gone)])).into_response())
}

#[derive(Deserialize)]
pub struct NewPassword {
    #[serde(default)]
    current: String,
    /// Empty takes the password away.
    next: String,
    #[serde(default)]
    device: String,
}

/// Sets, changes or removes the password and signs every other device out.
pub async fn change_password(State(app): State<App>, Extension(who): Extension<Who>, headers: HeaderMap, Json(change): Json<NewPassword>) -> Result<Response> {
    let _turn = app.sign_in_turn.lock().await;
    let stored: Option<String> = app.db().query_row("SELECT password FROM person WHERE id = ?", [who.person], |r| r.get(0))?;
    if let Some(stored) = stored
        && !matches(&change.current, stored).await?
    {
        return Err(Error::Invalid("wrong_password"));
    }
    let hash = if change.next.is_empty() { None } else { Some(hash(&change.next).await?) };
    if hash.is_some() && taken(&app, who.person, &change.next).await? {
        return Err(Error::Invalid("password_taken"));
    }
    let key = match &hash {
        Some(_) if who.owner => Some(tokio::task::spawn_blocking(move || backups::Key::new(&change.next)).await??),
        _ => None,
    };
    let db = app.db();
    if hash.is_none() && db.query_row("SELECT NOT ?1 OR EXISTS (SELECT 1 FROM person WHERE NOT owner)", [who.owner], |r| r.get(0))? {
        // Without a password the owner's view would be open to the other person.
        return Err(Error::Invalid("password_needed"));
    }
    let locks = hash.is_some();
    let tx = db.unchecked_transaction()?;
    tx.execute("UPDATE person SET password = ? WHERE id = ?", params![hash, who.person])?;
    if who.owner {
        backups::lock_with(&app, &tx, key.as_ref())?;
    }
    // A device from the time without a password has to sign in like the rest.
    tx.execute("DELETE FROM push WHERE person_id = ? AND session IS NULL", [who.person])?;
    tx.commit()?;
    let kept = session(&headers);
    let known = kept.is_some() && db.execute("UPDATE session SET device = device WHERE token_hash = ?", [&kept])? > 0;
    db.execute("DELETE FROM session WHERE person_id = ? AND token_hash IS NOT ?", params![who.person, kept])?;
    if locks && !known {
        return enter(&db, who.person, &change.device, &headers);
    }
    Ok(Json(serde_json::json!({})).into_response())
}

/// Two people with the same password could not be told apart.
async fn taken(app: &App, person: i64, password: &str) -> Result<bool> {
    let others = {
        let db = app.db();
        let mut read = db.prepare("SELECT password FROM person WHERE password IS NOT NULL AND id <> ?")?;
        read.query_map([person], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?
    };
    for hash in others {
        if matches(password, hash).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(Deserialize)]
pub struct Accept {
    code: String,
    password: String,
    #[serde(default)]
    device: String,
}

/// Turns an invitation into access of one's own.
pub async fn accept(State(app): State<App>, headers: HeaderMap, Json(new): Json<Accept>) -> Result<Response> {
    let _turn = app.sign_in_turn.lock().await;
    let sql = "SELECT person_id FROM invitation WHERE code_hash = ? AND until >= ?";
    let person: Option<i64> = app.db().query_row(sql, params![digest(&new.code), app.today()], |r| r.get(0)).optional()?;
    let Some(person) = person else {
        tokio::time::sleep(Duration::from_millis(700)).await;
        return Err(Error::Invalid("invitation_gone"));
    };
    let hash = hash(&new.password).await?;
    if taken(&app, person, &new.password).await? {
        return Err(Error::Invalid("password_taken"));
    }
    let db = app.db();
    db.execute("DELETE FROM invitation WHERE person_id = ?", [person])?;
    db.execute("UPDATE person SET password = ? WHERE id = ?", params![hash, person])?;
    // Whoever needs a new way in may have lost a device or a password.
    db.execute("DELETE FROM push WHERE person_id = ?", [person])?;
    db.execute("DELETE FROM session WHERE person_id = ?", [person])?;
    enter(&db, person, &new.device, &headers)
}

/// Writes down an invitation and returns the code for its link.
pub fn invite(db: &Connection, person: i64, today: Date) -> Result<String> {
    if !password_set(db)? {
        return Err(Error::Invalid("password_first"));
    }
    let code = hex::encode(random::<16>()?);
    db.execute("DELETE FROM invitation WHERE person_id = ?", [person])?;
    db.execute("INSERT INTO invitation VALUES (?, ?, ?)", params![digest(&code), person, days_later(today, INVITATION_DAYS)])?;
    Ok(code)
}

pub async fn require(State(app): State<App>, mut request: Request, next: Next) -> Result<Response> {
    let who = who(&app, &app.db(), request.headers())?.ok_or(Error::SignedOut)?;
    request.extensions_mut().insert(who);
    Ok(next.run(request).await)
}

/// Keeps other websites from sending changes along with the visitor's cookie,
/// or to an app that runs without a password.
pub async fn same_site(request: Request, next: Next) -> Result<Response> {
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    if reads || from_here(request.headers()) { Ok(next.run(request).await) } else { Err(Error::SignedOut) }
}

/// Browsers say where a request comes from in `Sec-Fetch-Site`, except to a
/// server without HTTPS, which only gets the `Origin`. Apps send neither.
fn from_here(headers: &HeaderMap) -> bool {
    match (text(headers, "sec-fetch-site"), text(headers, "origin")) {
        (Some(site), _) => matches!(site, "same-origin" | "none"),
        (None, Some(origin)) => origin.split_once("://").is_some_and(|(_, at)| Some(at) == text(headers, "host")),
        (None, None) => true,
    }
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

/// Any website can point its own name at this server and would then count as
/// the app itself, so an app without a password only answers to names that
/// nobody outside can own.
fn at_home(app: &App, headers: &HeaderMap) -> bool {
    let Some(host) = text(headers, "host") else { return true };
    let Ok(host) = host.to_lowercase().parse::<Authority>() else { return false };
    let host = host.host().trim_end_matches('.');
    host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok() || inside(host) || app.hosts.iter().any(|h| h == host)
}

pub fn password_set(db: &Connection) -> Result<bool> {
    Ok(db.query_row("SELECT password IS NOT NULL FROM person WHERE owner", [], |r| r.get(0))?)
}

async fn hash(password: &str) -> Result<String> {
    if password.chars().count() < SHORTEST {
        return Err(Error::Invalid("password_too_short"));
    }
    let password = password.to_owned();
    let hash = tokio::task::spawn_blocking(move || Argon2::default().hash_password(password.as_bytes()).map(|h| h.to_string())).await?;
    hash.map_err(|e| Error::Internal(anyhow::anyhow!("hash the password: {e}")))
}

async fn matches(password: &str, hash: String) -> Result<bool> {
    let password = password.to_owned();
    Ok(tokio::task::spawn_blocking(move || PasswordHash::new(&hash).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())).await?)
}

fn start_session(db: &Connection, person: i64, device: &str) -> Result<String> {
    let token = hex::encode(random::<32>()?);
    db.execute("INSERT INTO session (token_hash, person_id, device, seen) VALUES (?, ?, ?, date('now'))", params![digest(&token), person, device])?;
    Ok(token)
}

pub fn enter(db: &Connection, person: i64, device: &str, headers: &HeaderMap) -> Result<Response> {
    let token = start_session(db, person, device)?;
    let secure = if text(headers, "x-forwarded-proto") == Some("https") { "; Secure" } else { "" };
    let cookie = format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000{secure}");
    Ok((AppendHeaders([(header::SET_COOKIE, cookie)]), Json(serde_json::json!({ "token": token }))).into_response())
}

/// Browsers send the cookie, the phone app a bearer token.
fn token(headers: &HeaderMap) -> Option<&str> {
    let bearer = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
    bearer.or_else(|| {
        let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
        cookies.split("; ").find_map(|c| c.strip_prefix(COOKIE)?.strip_prefix('='))
    })
}

pub fn who(app: &App, db: &Connection, headers: &HeaderMap) -> Result<Option<Who>> {
    if let Some(token) = token(headers) {
        let sql = "UPDATE session SET seen = date('now') WHERE token_hash = ? RETURNING person_id";
        let person: Option<i64> = db.query_row(sql, [digest(token)], |r| r.get(0)).optional()?;
        if let Some(person) = person {
            let read = |r: &rusqlite::Row| Ok(Who { person, name: r.get(0)?, owner: r.get(1)? });
            return Ok(Some(db.query_row("SELECT name, owner FROM person WHERE id = ?", [person], read)?));
        }
    }
    if password_set(db)? {
        return Ok(None);
    }
    if at_home(app, headers) { Ok(Some(Who::owner())) } else { Err(Error::Invalid("host_unknown")) }
}

/// How the session of a request is written down.
pub fn session(headers: &HeaderMap) -> Option<Vec<u8>> {
    token(headers).map(digest)
}

pub fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

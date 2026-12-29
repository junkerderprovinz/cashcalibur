use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::uri::Authority;
use jiff::Timestamp;
use reqwest::Url;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use webauthn_rs_core::WebauthnCore;
use webauthn_rs_core::proto::{
    AuthenticationState, Credential, Mediation, PublicKeyCredential, RegisterPublicKeyCredential, RegistrationState, UserVerificationPolicy,
};

use super::NAME;
use super::caller::{Caller, Cookie};
use super::login::{must_be_locked, welcome};
use super::refusal::{Answer, Body, Refusal, Reply, refuse};
use super::session::Member;
use crate::app::App;
use crate::error::Result;
use crate::ids::Id;

const MINUTES: i64 = 5;
const LOGIN: Cookie = Cookie { name: "cashcalibur-passkey", path: "/api/signin/v1/login/passkey", seconds: MINUTES * 60 };
const NEW: Cookie = Cookie { name: "cashcalibur-passkey", path: "/api/signin/v1/me/passkeys", seconds: MINUTES * 60 };
const LONGEST_NAME: usize = 64;

/// The challenges that were answered, by when they are out of time anyway.
#[derive(Default)]
pub struct Answered(Mutex<HashMap<Vec<u8>, i64>>);

impl Answered {
    /// Notes an answer and says whether it was the first one.
    fn first(&self, challenge: Vec<u8>) -> bool {
        let now = Timestamp::now().as_second();
        let mut answered = self.0.lock().unwrap_or_else(|e| e.into_inner());
        answered.retain(|_, until| now < *until);
        answered.insert(challenge, now + MINUTES * 60).is_none()
    }
}

/// The address the browser sees. Passkeys belong to a host name and only work
/// over HTTPS, or on the machine itself.
fn address(caller: &Caller) -> Option<Url> {
    let host = caller.header("host")?.parse::<Authority>().ok()?;
    let scheme = if caller.https() { "https" } else { "http" };
    let url = Url::parse(&format!("{scheme}://{host}")).ok()?;
    let name = url.domain()?;
    (caller.https() || name == "localhost").then_some(url)
}

/// Many proxies pass the name on without its port, and passkeys belong to the
/// name alone.
fn here(caller: &Caller) -> Result<(WebauthnCore, String), Refusal> {
    let Some(url) = address(caller) else { return refuse(StatusCode::CONFLICT, "passkeysUnavailable") };
    let host = url.domain().unwrap_or_default().to_owned();
    let patience = Duration::from_secs(MINUTES as u64 * 60);
    Ok((WebauthnCore::new_unsafe_experts_only(NAME, &host, vec![url], patience, None, Some(true)), host))
}

pub fn any_here(db: &Connection, caller: &Caller) -> Result<bool> {
    let Some(url) = address(caller) else { return Ok(false) };
    Ok(db.query_row("SELECT EXISTS (SELECT 1 FROM passkey WHERE host = ?)", [url.domain()], |r| r.get(0))?)
}

fn read<T: DeserializeOwned>(answer: Value) -> Result<T, Refusal> {
    serde_json::from_value(answer).or_else(|_| refuse(StatusCode::UNAUTHORIZED, "passkeyRefused"))
}

pub async fn ask(State(app): State<App>, caller: Caller) -> Answer {
    must_be_locked(&app.db())?;
    let (passkeys, _) = here(&caller)?;
    let ask = passkeys.new_challenge_authenticate_builder(vec![], Some(UserVerificationPolicy::Required))?;
    let (mut options, state) = passkeys.generate_challenge_authenticate(ask)?;
    // The browser offers its passkeys inside the password field.
    options.mediation = Some(Mediation::Conditional);
    let cookie = LOGIN.seal(&app, &caller, &(&options.public_key.challenge, state))?;
    Ok(Reply { body: serde_json::to_value(options)?, cookies: vec![cookie] })
}

pub async fn login(State(app): State<App>, caller: Caller, Body(answer): Body<Value>) -> Answer {
    let mut db = app.db();
    let tx = db.transaction()?;
    must_be_locked(&tx)?;
    let (passkeys, host) = here(&caller)?;
    let asked = LOGIN.open::<(Vec<u8>, AuthenticationState)>(&app, &caller);
    let Some((challenge, state)) = asked else { return refuse(StatusCode::UNAUTHORIZED, "passkeyRefused") };
    let answer: PublicKeyCredential = read(answer)?;
    // The library only looks at this when a passkey is made.
    let in_a_frame = serde_json::from_slice::<Value>(&answer.response.client_data_json).is_ok_and(|said| said["crossOrigin"] == true);
    if in_a_frame {
        return refuse(StatusCode::UNAUTHORIZED, "passkeyRefused");
    }
    let sql = "SELECT k.id, k.person_id, k.public_key FROM passkey k JOIN person p ON p.id = k.person_id
               WHERE k.credential = ? AND k.host = ? AND p.handle = ? AND p.password IS NOT NULL";
    let of = params![answer.raw_id.as_slice(), host, answer.response.user_handle.as_deref()];
    let known = tx.query_row(sql, of, |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))).optional()?;
    let Some((id, person, key)) = known else { return refuse(StatusCode::UNAUTHORIZED, "passkeyUnknown") };
    let mut key: Credential = serde_json::from_str(&key)?;
    let Ok(proof) = passkeys.authenticate_single_credential(&answer, &state, &key) else {
        return refuse(StatusCode::UNAUTHORIZED, "passkeyRefused");
    };
    if !app.door.answered.first(challenge) {
        return refuse(StatusCode::UNAUTHORIZED, "passkeyRefused");
    }
    key.counter = proof.counter();
    key.backup_state = proof.backup_state();
    tx.execute("UPDATE passkey SET public_key = ?, used = ? WHERE id = ?", params![serde_json::to_string(&key)?, now(), id])?;
    let mut reply = welcome(&app, &tx, person, "passkey", &caller)?;
    tx.commit()?;
    reply.cookies.push(LOGIN.clear(&caller));
    Ok(reply)
}

fn now() -> String {
    Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub async fn list(State(app): State<App>, member: Member) -> Answer {
    let host = address(&member.caller).and_then(|url| url.domain().map(str::to_owned));
    let db = app.db();
    let mut keys = db.prepare("SELECT id, name, host, public_key, created, used FROM passkey WHERE person_id = ? ORDER BY id")?;
    let mut rows = keys.query([member.who.person])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let (made_for, key): (String, String) = (r.get(2)?, r.get(3)?);
        let mut passkey = json!({
            "id": r.get::<_, Id>(0)?, "name": r.get::<_, String>(1)?, "created": r.get::<_, String>(4)?, "rpID": made_for,
            "synced": serde_json::from_str::<Credential>(&key)?.backup_state, "here": host.as_ref() == Some(&made_for),
        });
        if let Some(used) = r.get::<_, Option<String>>(5)? {
            passkey["used"] = json!(used);
        }
        list.push(passkey);
    }
    Ok(json!({ "passkeys": list }).into())
}

pub async fn offer(State(app): State<App>, member: Member) -> Answer {
    let (passkeys, host) = here(&member.caller)?;
    let db = app.db();
    member.session.must_be_fresh(&db)?;
    let handle: Vec<u8> = db.query_row("SELECT handle FROM person WHERE id = ?", [member.who.person], |r| r.get(0))?;
    let name = if member.who.name.is_empty() { NAME } else { &member.who.name };
    let new = passkeys.new_challenge_register_builder(&handle, name, name)?;
    let new = new.user_verification_policy(UserVerificationPolicy::Required).require_resident_key(true);
    let (options, state) = passkeys.generate_challenge_register(new)?;
    let cookie = NEW.seal(&app, &member.caller, &(member.who.person, &options.public_key.challenge, state))?;
    let mut body = serde_json::to_value(options)?;
    // Only the browser needs to know them, and the cookie has little room.
    let mut mine = db.prepare("SELECT credential FROM passkey WHERE person_id = ? AND host = ?")?;
    let mine = mine.query_map(params![member.who.person, host], |r| r.get::<_, Vec<u8>>(0))?;
    let mine = mine.map(|id| Ok(json!({ "type": "public-key", "id": data_encoding::BASE64URL_NOPAD.encode(&id?) })));
    body["publicKey"]["excludeCredentials"] = json!(mine.collect::<rusqlite::Result<Vec<_>>>()?);
    Ok(Reply { body, cookies: vec![cookie] })
}

#[derive(Deserialize)]
pub struct New {
    #[serde(default)]
    name: String,
    #[serde(default)]
    credential: Value,
}

pub async fn add(State(app): State<App>, member: Member, Body(new): Body<New>) -> Answer {
    let (passkeys, host) = here(&member.caller)?;
    let mut db = app.db();
    let tx = db.transaction()?;
    member.session.must_be_fresh(&tx)?;
    member.must_still_be_in(&tx)?;
    let asked = NEW.open::<(i64, Vec<u8>, RegistrationState)>(&app, &member.caller).filter(|(of, ..)| *of == member.who.person);
    let Some((_, challenge, state)) = asked else { return refuse(StatusCode::UNAUTHORIZED, "passkeyRefused") };
    let answer: RegisterPublicKeyCredential = read(new.credential)?;
    let Ok(key) = passkeys.register_credential(&answer, &state, None) else {
        return refuse(StatusCode::UNAUTHORIZED, "passkeyRefused");
    };
    if !app.door.answered.first(challenge) {
        return refuse(StatusCode::UNAUTHORIZED, "passkeyRefused");
    }
    // The device holds the passkey by this time, so a long name is cut and not refused.
    let typed: String = new.name.trim().chars().take(LONGEST_NAME).collect();
    let name = if typed.is_empty() { "Passkey" } else { &typed };
    let sql = "INSERT OR IGNORE INTO passkey (person_id, name, host, credential, public_key, created) VALUES (?, ?, ?, ?, ?, ?)";
    if tx.execute(sql, params![member.who.person, name, host, key.cred_id.as_slice(), serde_json::to_string(&key)?, now()])? == 0 {
        return refuse(StatusCode::CONFLICT, "passkeyRefused");
    }
    let id: Id = tx.query_row("SELECT last_insert_rowid()", [], |r| r.get(0))?;
    tx.commit()?;
    Ok(Reply { body: json!({ "id": id }), cookies: vec![NEW.clear(&member.caller)] })
}

fn fitting(name: &str) -> Option<&str> {
    let name = name.trim();
    (!name.is_empty() && name.chars().count() <= LONGEST_NAME).then_some(name)
}

#[derive(Deserialize)]
pub struct Name {
    #[serde(default)]
    name: String,
}

pub async fn rename(State(app): State<App>, member: Member, Path(id): Path<String>, Body(new): Body<Name>) -> Answer {
    let Some(name) = fitting(&new.name) else { return refuse(StatusCode::BAD_REQUEST, "nameInvalid") };
    let db = app.db();
    member.must_still_be_in(&db)?;
    changed(db.execute("UPDATE passkey SET name = ? WHERE id = ? AND person_id = ?", params![name, id, member.who.person])?)
}

pub async fn remove(State(app): State<App>, member: Member, Path(id): Path<String>) -> Answer {
    let mut db = app.db();
    let tx = db.transaction()?;
    member.session.must_be_fresh(&tx)?;
    let gone = tx.execute("DELETE FROM passkey WHERE id = ? AND person_id = ?", params![id, member.who.person])?;
    if gone > 0 {
        member.end_by_passkey(&app, &tx)?;
    }
    tx.commit()?;
    changed(gone)
}

pub fn forget(db: &Connection, person: i64) -> Result {
    db.execute("DELETE FROM passkey WHERE person_id = ?", [person])?;
    Ok(())
}

fn changed(rows: usize) -> Answer {
    if rows == 0 { refuse(StatusCode::NOT_FOUND, "notFound") } else { Ok(json!({}).into()) }
}

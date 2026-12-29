//! The way of a user to their bank and back.

use axum::Json;
use axum::extract::{Extension, Query, State};
use axum::http::StatusCode;
use axum::response::Redirect;
use jiff::{Timestamp, ToSpan};
use reqwest::Url;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::service::{LOGIN, Login, Service};
use super::{Access, Account, Bank};
use crate::app::App;
use crate::auth::{Who, digest};
use crate::calendar::day_of;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::secrets::{self, random};
use crate::settings;
use crate::ways::{self, Delivered, RESTORED};

/// Where a bank sends the browser back to.
const RETURN: &str = "/api/enable/return";
/// How many minutes a return waits to be confirmed. The code of the service does
/// not live long either.
const WAITS: i64 = 10;
/// How many wrong secrets a return stands.
const TRIES: i64 = 5;

pub async fn look(State(app): State<App>) -> Result<Json<Value>> {
    let ready = app.vault.read::<Login>(&app.db(), LOGIN)?.is_some();
    Ok(Json(json!({ "ready": ready })))
}

#[derive(Deserialize)]
pub struct SetUp {
    app: String,
    key: String,
    address: String,
}

#[derive(Serialize)]
pub struct Checked {
    /// Whether accounts have been linked to the application yet.
    active: bool,
    redirect: String,
    /// Whether the application may send people back here.
    allowed: bool,
}

#[derive(Deserialize)]
struct Application {
    active: bool,
    #[serde(default)]
    redirect_urls: Vec<String>,
}

pub async fn set_up(State(app): State<App>, Extension(who): Extension<Who>, Json(new): Json<SetUp>) -> Result<Json<Checked>> {
    who.must_own()?;
    let redirect = redirect(&new.address)?;
    let login = Login { app: new.app.trim().to_owned(), key: new.key };
    if login.app.is_empty() || login.key.trim().is_empty() {
        return Err(Error::Invalid("field_missing"));
    }
    let asked: Result<Application> = Service::with(&app.outside, &login)?.get("/application", &[]).await;
    let found = asked.map_err(|e| if e.code() == "access_refused" { Error::Invalid("key_wrong") } else { e })?;
    app.write(&who, |db| app.vault.write(db, LOGIN, &login))?;
    Ok(Json(Checked { active: found.active, allowed: found.redirect_urls.contains(&redirect), redirect }))
}

pub async fn forget(State(app): State<App>, Extension(who): Extension<Who>) -> Result<StatusCode> {
    who.must_own()?;
    app.write(&who, |db| secrets::forget(db, LOGIN))?;
    Ok(StatusCode::NO_CONTENT)
}

/// The address the browser shows for this server, which the server itself
/// cannot know behind a proxy.
fn redirect(address: &str) -> Result<String> {
    let url = Url::parse(address).ok().filter(|u| matches!(u.scheme(), "http" | "https")).ok_or(Error::Invalid("address_wrong"))?;
    Ok(format!("{}{RETURN}", url.origin().ascii_serialization()))
}

#[derive(Deserialize)]
struct Offers {
    aspsps: Vec<Offer>,
}

#[derive(Deserialize)]
struct Offer {
    #[serde(flatten)]
    bank: Bank,
    psu_types: Vec<String>,
    /// How many seconds a consent can last.
    maximum_consent_validity: i64,
}

#[derive(Serialize)]
pub struct Listed {
    #[serde(flatten)]
    bank: Bank,
    personal: bool,
    business: bool,
    /// The bank here that is connected to it.
    connected: Option<String>,
}

#[derive(Deserialize)]
pub struct Country {
    country: Option<String>,
}

/// Every bank of one country or of all.
pub async fn banks(State(app): State<App>, Extension(who): Extension<Who>, Query(of): Query<Country>) -> Result<Json<Vec<Listed>>> {
    let query: Vec<_> = [("service", "AIS".to_owned())].into_iter().chain(of.country.map(|c| ("country", c))).collect();
    let offers: Offers = Service::of(&app)?.get("/aspsps", &query).await?;
    let connected = connected(&app, &who)?;
    let list = offers.aspsps.into_iter().map(|o| Listed {
        personal: o.psu_types.iter().any(|t| t == "personal"),
        business: o.psu_types.iter().any(|t| t == "business"),
        connected: connected.iter().find(|(_, bank)| *bank == o.bank).map(|(name, _)| name.clone()),
        bank: o.bank,
    });
    Ok(Json(list.collect()))
}

fn connected(app: &App, who: &Who) -> Result<Vec<(String, Bank)>> {
    let db = app.db();
    let mut read = db.prepare("SELECT name, access FROM bank WHERE holder = ? AND way = 'enable' AND access IS NOT NULL")?;
    let list = read.query_map([who.person], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(String, Vec<u8>)>>>()?;
    list.into_iter().map(|(name, access)| Ok((name, app.vault.unseal::<Access>(&access)?.bank))).collect()
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Start {
    /// Allows a bank that is known here for another while.
    Renew { renew: String, address: String },
    New {
        bank: String,
        country: String,
        address: String,
        #[serde(default)]
        business: bool,
    },
}

/// Returns the address at which the user allows the access.
pub async fn start(State(app): State<App>, Extension(who): Extension<Who>, Json(start): Json<Start>) -> Result<Json<Value>> {
    let (known, bank, business, address) = match start {
        Start::New { bank, country, address, business } => (None, Bank { name: bank, country }, business, address),
        Start::Renew { renew, address } => {
            let sql = "SELECT id, access FROM bank WHERE name = ? AND holder = ? AND way = 'enable'";
            let (id, access): (Id, Option<Vec<u8>>) = app.db().query_row(sql, params![renew, who.person], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let access: Access = app.vault.unseal(&access.ok_or(Error::Upstream("access_missing"))?)?;
            (Some(id), access.bank, access.business, address)
        }
    };
    let redirect = redirect(&address)?;
    let service = Service::of(&app)?;
    let offers: Offers = service.get("/aspsps", &[("country", bank.country.clone())]).await?;
    let offer = offers.aspsps.into_iter().find(|o| o.bank == bank).ok_or(Error::Invalid("bank_unknown"))?;
    let kind = if business { "business" } else { "personal" };
    let kind = offer.psu_types.iter().find(|t| *t == kind).or(offer.psu_types.first()).map_or(kind, |t| t.as_str());
    let state = hex::encode(random::<32>()?);
    let now = Timestamp::now();
    // An hour less, so that a clock that runs ahead does not ask for too much.
    let until = Timestamp::from_second(now.as_second() + offer.maximum_consent_validity - 3600)?;
    let body = json!({
        "access": { "valid_until": until, "balances": true, "transactions": true },
        "aspsp": bank,
        "state": state,
        "redirect_url": redirect,
        "psu_type": kind,
    });
    #[derive(Deserialize)]
    struct Sent {
        url: String,
    }
    let sent: Sent = service.post("/auth", &body).await?;
    let db = app.read(&who)?;
    db.execute("DELETE FROM consent WHERE julianday(until) < julianday(?)", [now])?;
    db.execute(
        "INSERT INTO consent (state_hash, person_id, bank_id, until, bank) VALUES (?, ?, ?, ?, ?)",
        params![digest(&state), who.person, known, now + 1.hour(), bank.name],
    )?;
    Ok(Json(json!({ "url": sent.url })))
}

#[derive(Deserialize)]
pub struct Back {
    #[serde(default)]
    state: String,
    code: Option<String>,
    error: Option<String>,
}

/// Where the bank sends the browser. That can be the one of somebody else who
/// was given the link, so this only keeps the code of the service and hands the
/// browser a secret. The cookie does not come along from another website, so
/// the state alone says whose way this is.
pub async fn back(State(app): State<App>, Query(back): Query<Back>) -> Redirect {
    match arrive(&app, back) {
        Ok(secret) => Redirect::to(&format!("/?arrived={secret}")),
        Err(e) => {
            tracing::warn!("return from a bank: {}", e.code());
            Redirect::to(&format!("/?trouble={}", e.code()))
        }
    }
}

const FAILED: Error = Error::Upstream("authorization_failed");

fn arrive(app: &App, back: Back) -> Result<String> {
    let (state, now) = (digest(&back.state), Timestamp::now());
    let sql = "SELECT person_id FROM consent WHERE state_hash = ? AND code IS NULL AND julianday(until) >= julianday(?)";
    let person: Option<i64> = app.db().query_row(sql, params![state, now], |r| r.get(0)).optional()?;
    let who = Who::of(&app.db(), person.ok_or(FAILED)?)?;
    let Some(code) = back.code.filter(|_| back.error.is_none()) else {
        app.db().execute("DELETE FROM consent WHERE state_hash = ?", [state])?;
        return Err(if back.error.as_deref() == Some("access_denied") { Error::Upstream("authorization_declined") } else { FAILED });
    };
    let secret = format!("{:06}", u64::from_le_bytes(random()?) % 1_000_000);
    app.write(&who, |db| {
        let sql = "UPDATE consent SET code = ?, secret_hash = ?, until = ? WHERE state_hash = ? AND code IS NULL";
        match db.execute(sql, params![app.vault.seal(&code)?, digest(&secret), now + WAITS.minutes(), state])? {
            0 => Err(FAILED),
            _ => Ok(()),
        }
    })?;
    Ok(secret)
}

/// The bank whose consent has arrived for this person.
pub fn waiting(db: &Connection, who: &Who) -> Result<Option<String>> {
    let sql = "SELECT bank FROM consent WHERE person_id = ? AND code IS NOT NULL AND julianday(until) >= julianday(?) ORDER BY until DESC LIMIT 1";
    Ok(db.query_row(sql, params![who.person, Timestamp::now()], |r| r.get(0)).optional()?)
}

#[derive(Deserialize)]
struct Session {
    #[serde(default)]
    accounts: Vec<Account>,
    aspsp: Bank,
    psu_type: String,
    access: Granted,
}

#[derive(Deserialize)]
struct Granted {
    valid_until: Timestamp,
}

#[derive(Deserialize)]
pub struct Confirm {
    /// The secret that the browser got which came back.
    code: String,
}

#[derive(Serialize)]
pub struct Confirmed {
    bank: String,
    /// Where the bank brings an account that is new, the newest one from before.
    known: Option<Id>,
}

/// Whoever started says that the consent is theirs. Only then the service is
/// asked for the accounts, and the app begins to fetch.
pub async fn confirm(State(app): State<App>, Extension(who): Extension<Who>, Json(given): Json<Confirm>) -> Result<Json<Confirmed>> {
    let kept = app.write(&who, |db| take(db, &who, &given.code))??;
    // On its own, since the code works once and a phone may hang up meanwhile.
    Ok(Json(tokio::spawn(redeem(app, who, kept)).await??))
}

async fn redeem(app: App, who: Who, (known, code, restored): Kept) -> Result<Confirmed> {
    let code: String = app.vault.unseal(&code)?;
    let session: Session = Service::of(&app)?.post("/sessions", &json!({ "code": code })).await?;
    if session.accounts.is_empty() {
        return Err(Error::Upstream("no_accounts"));
    }
    let until = day_of(session.access.valid_until);
    let access = Access { bank: session.aspsp, business: session.psu_type == "business", accounts: session.accounts };
    let (bank, name, known) = app.write(&who, |db| {
        // A backup can have other people and banks behind the same numbers.
        if settings::read::<i64>(db, RESTORED)? != restored {
            return Err(FAILED);
        }
        let (bank, name) = place(&app, db, &who, known, &access)?;
        let mut new = false;
        for a in access.accounts.iter().filter(|a| a.uid.is_some()) {
            new |= ways::find(db, bank, &a.reference(), a.iban())?.is_none();
        }
        let newest = db.query_row("SELECT coalesce(max(id), 0) FROM account WHERE holder = ?", [who.person], |r| r.get(0))?;
        db.execute(
            "UPDATE bank SET access = ?, valid_until = ?, trouble = NULL, loading = 1, due_at = ? WHERE id = ?",
            params![app.vault.seal(&access)?, until, Timestamp::now() + 1.hour(), bank],
        )?;
        Ok((bank, name, new.then_some(newest)))
    })?;
    tokio::spawn(async move {
        if let Err(e) = ways::refresh_anew(&app, bank).await {
            tracing::warn!("fetch a new bank: {}", e.code());
        }
    });
    Ok(Confirmed { bank: name, known })
}

/// What a return has left for the person: the bank to renew, the sealed code of
/// the service, and which backup is in place.
type Kept = (Option<Id>, Vec<u8>, Option<i64>);

/// Takes a return out for whoever knows its secret. A wrong one counts against
/// all that wait for this person, so the refusal must not undo the change.
fn take(db: &Connection, who: &Who, secret: &str) -> Result<Result<Kept>> {
    db.execute("DELETE FROM consent WHERE julianday(until) < julianday(?)", [Timestamp::now()])?;
    let sql = "DELETE FROM consent WHERE person_id = ? AND secret_hash = ? AND code IS NOT NULL RETURNING bank_id, code";
    let kept = db.query_row(sql, params![who.person, digest(secret)], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if let Some((bank, code)) = kept {
        return Ok(Ok((bank, code, settings::read(db, RESTORED)?)));
    }
    db.execute("UPDATE consent SET tries = tries + 1 WHERE person_id = ? AND code IS NOT NULL", [who.person])?;
    db.execute("DELETE FROM consent WHERE tries >= ?", [TRIES])?;
    Ok(Err(if waiting(db, who)?.is_some() { Error::Invalid("confirmation_wrong") } else { FAILED }))
}

/// The bank to renew, or the one that has these accounts already, or a new one.
fn place(app: &App, db: &Connection, who: &Who, known: Option<Id>, access: &Access) -> Result<(Id, String)> {
    if let Some(id) = known {
        let sql = "SELECT name FROM bank WHERE id = ? AND holder = ? AND way = 'enable'";
        return Ok((id, db.query_row(sql, params![id, who.person], |r| r.get(0))?));
    }
    let accounts: Vec<Delivered> =
        access.accounts.iter().map(|a| Delivered { reference: a.reference(), iban: a.iban().map(str::to_owned), ..Delivered::default() }).collect();
    let (bank, name) =
        ways::place(db, who, "enable", &access.bank.name, &accounts, |bank| Ok(ways::belong(db, bank, &accounts)? || never_delivered(app, db, bank, access)?))?;
    db.execute("DELETE FROM no_account WHERE bank_id = ?", [bank])?;
    Ok((bank, name))
}

/// Whether a consent for the same accounts is here that has brought nothing yet.
fn never_delivered(app: &App, db: &Connection, bank: Id, access: &Access) -> Result<bool> {
    let sql = "SELECT access FROM bank WHERE id = ? AND id NOT IN (SELECT bank_id FROM account WHERE bank_id IS NOT NULL)";
    let sealed: Option<Option<Vec<u8>>> = db.query_row(sql, [bank], |r| r.get(0)).optional()?;
    let Some(sealed) = sealed.flatten() else { return Ok(false) };
    let old: Access = app.vault.unseal(&sealed)?;
    Ok(old.accounts.iter().any(|a| access.accounts.iter().any(|b| b.reference() == a.reference())))
}

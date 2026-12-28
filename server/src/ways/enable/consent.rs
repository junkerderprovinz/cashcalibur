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
    db.execute("INSERT INTO consent VALUES (?, ?, ?, ?)", params![digest(&state), who.person, known, now + 1.hour()])?;
    Ok(Json(json!({ "url": sent.url })))
}

#[derive(Deserialize)]
pub struct Back {
    #[serde(default)]
    state: String,
    code: Option<String>,
    error: Option<String>,
}

/// Where the bank sends the browser. The cookie does not come along from
/// another website, so the state has to vouch for the user.
pub async fn back(State(app): State<App>, Query(back): Query<Back>) -> Redirect {
    let said = match arrive(&app, back).await {
        Ok((bank, known)) => vec![("bank", bank)].into_iter().chain(known.map(|id| ("known", id.to_string()))).collect(),
        Err(e) => {
            tracing::warn!("return from a bank: {}", e.code());
            vec![("trouble", e.code().to_owned())]
        }
    };
    let query = Url::parse_with_params("http://here", said).ok().and_then(|u| u.query().map(str::to_owned));
    Redirect::to(&format!("/?{}", query.unwrap_or_default()))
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

/// Writes the new consent down and begins to fetch. Returns the bank's name and,
/// where it brings an account that is new, the newest one from before.
async fn arrive(app: &App, back: Back) -> Result<(String, Option<i64>)> {
    let failed = Error::Upstream("authorization_failed");
    let sql = "DELETE FROM consent WHERE state_hash = ?1 AND julianday(until) >= julianday(?2) RETURNING person_id, bank_id";
    let (known, restored): (Option<(i64, Option<Id>)>, Option<i64>) = {
        let db = app.db();
        let known = db.query_row(sql, params![digest(&back.state), Timestamp::now()], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        (known, settings::read(&db, RESTORED)?)
    };
    let Some((person, known)) = known else { return Err(failed) };
    if let Some(error) = back.error {
        return Err(if error == "access_denied" { Error::Upstream("authorization_declined") } else { failed });
    }
    let Some(code) = back.code else { return Err(failed) };
    let session: Session = Service::of(app)?.post("/sessions", &json!({ "code": code })).await?;
    if session.accounts.is_empty() {
        return Err(Error::Upstream("no_accounts"));
    }
    let until = day_of(session.access.valid_until);
    let access = Access { bank: session.aspsp, business: session.psu_type == "business", accounts: session.accounts };
    let who = Who::of(&app.db(), person)?;
    let (bank, name, known) = app.write(&who, |db| {
        // A backup can have other people and banks behind the same numbers.
        if settings::read::<i64>(db, RESTORED)? != restored {
            return Err(failed);
        }
        let (bank, name) = place(app, db, &who, known, &access)?;
        let mut new = false;
        for a in access.accounts.iter().filter(|a| a.uid.is_some()) {
            new |= ways::find(db, bank, &a.reference(), a.iban())?.is_none();
        }
        let newest = db.query_row("SELECT coalesce(max(id), 0) FROM account WHERE holder = ?", [person], |r| r.get(0))?;
        db.execute(
            "UPDATE bank SET access = ?, valid_until = ?, trouble = NULL, loading = 1, due_at = ? WHERE id = ?",
            params![app.vault.seal(&access)?, until, Timestamp::now() + 1.hour(), bank],
        )?;
        Ok((bank, name, new.then_some(newest)))
    })?;
    let app = app.clone();
    tokio::spawn(async move {
        if let Err(e) = ways::refresh_anew(&app, bank).await {
            tracing::warn!("fetch a new bank: {}", e.code());
        }
    });
    Ok((name, known))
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

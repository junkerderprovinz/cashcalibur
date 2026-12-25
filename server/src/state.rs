use std::collections::BTreeMap;
use std::convert::Infallible;

use axum::Json;
use axum::extract::{Extension, Query, State as Shared};
use axum::response::sse::{Event, KeepAlive};
use axum::response::{IntoResponse, Sse};
use futures_util::stream;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::broadcast::error::RecvError;

use crate::app::App;
use crate::auth::{self, Caller, Who};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::{accounts, backups, bookings, categories, contracts, goals, loans, people, prices, projects, rates, recurring, rules, ways};

/// What a client shows. Bookings come as changes since the revision it knows,
/// the rest is small enough to come whole.
#[derive(Serialize)]
pub struct State {
    rev: i64,
    /// The bookings are all there are, not only the changed ones.
    full: bool,
    today: Date,
    currency: String,
    person: Person,
    bookings: Vec<bookings::Booking>,
    gone: Vec<Id>,
    accounts: Vec<accounts::Account>,
    banks: Vec<Bank>,
    categories: Vec<categories::Category>,
    contracts: Vec<contracts::Contract>,
    candidates: Vec<contracts::Contract>,
    rules: Vec<rules::Rule>,
    goals: Vec<goals::Goal>,
    loans: Vec<loans::Loan>,
    projects: Vec<projects::Project>,
    positions: Vec<accounts::Position>,
    coins: BTreeMap<String, Coin>,
    upcoming: Vec<recurring::Expected>,
    worth: Vec<accounts::Worth>,
    partner: Option<people::Partner>,
    prefs: BTreeMap<String, Value>,
    ki: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backups: Option<backups::Settings>,
    /// Whether the app asks for a password.
    locked: bool,
}

#[derive(Serialize)]
struct Person {
    id: Id,
    name: String,
    owner: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bank {
    name: String,
    via: String,
    until: Option<String>,
    synced: Option<String>,
    trouble: Option<String>,
    /// Older bookings are still on their way.
    loading: bool,
    /// The app has given up on it until the user asks for it.
    given_up: bool,
}

#[derive(Serialize)]
struct Coin {
    name: String,
    price: f64,
    /// The last price of an earlier day.
    before: Option<f64>,
    at: String,
}

#[derive(Deserialize)]
pub struct Since {
    #[serde(default)]
    pub since: i64,
}

pub async fn read(Shared(app): Shared<App>, Extension(who): Extension<Who>, Query(known): Query<Since>) -> Result<Json<State>> {
    collect(&app, &who, known.since).map(Json)
}

pub fn collect(app: &App, who: &Who, since: i64) -> Result<State> {
    let today = app.today();
    let db = app.read(who)?;
    let rev = db.query_row("SELECT rev FROM clock", [], |r| r.get(0))?;
    let fresh_from: i64 = db.query_row("SELECT fresh_from FROM person WHERE id = ?", [who.person], |r| r.get(0))?;
    // A restored backup can be behind what a client knows.
    let full = since <= 0 || since < fresh_from || since > rev;
    let since = if full { -1 } else { since };
    Ok(State {
        rev,
        full,
        today,
        currency: rates::main(&db)?,
        person: Person { id: Id(who.person), name: who.name.clone(), owner: who.owner },
        bookings: bookings::since(&db, since)?,
        gone: if full { vec![] } else { bookings::gone_since(&db, since)? },
        accounts: accounts::list(&db)?,
        banks: banks(&db)?,
        categories: categories::list(&db)?,
        contracts: contracts::list(&db)?,
        candidates: recurring::candidates(&db, today)?.into_iter().map(|c| c.into_contract(&db)).collect::<Result<_>>()?,
        rules: rules::list(&db)?,
        goals: goals::list(&db)?,
        loans: loans::list(&db)?,
        projects: projects::list(&db)?,
        positions: accounts::positions(&db, today)?,
        coins: coins(&db, today)?,
        upcoming: recurring::upcoming(&db, today)?,
        worth: accounts::worth(&db, today)?,
        partner: people::partner(&db, who)?,
        prefs: people::prefs(&db, who)?,
        ki: people::ki(&db, who)?,
        backups: if who.owner { Some(backups::settings(&db)?) } else { None },
        locked: auth::password_set(&db)?,
    })
}

fn banks(db: &Connection) -> Result<Vec<Bank>> {
    let mut read = db.prepare(
        "SELECT name, way, valid_until, synced_at, trouble, loading, refusals >= ? FROM bank
         WHERE (SELECT owner FROM temp.me) OR id IN (SELECT bank_id FROM account WHERE id IN temp.visible) ORDER BY id",
    )?;
    let list = read.query_map([ways::fints::TRIES], |r| {
        Ok(Bank { name: r.get(0)?, via: r.get(1)?, until: r.get(2)?, synced: r.get(3)?, trouble: r.get(4)?, loading: r.get(5)?, given_up: r.get(6)? })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

fn coins(db: &Connection, today: Date) -> Result<BTreeMap<String, Coin>> {
    let mut before = db.prepare(prices::BEFORE)?;
    let mut read = db.prepare("SELECT sign, name, price, at FROM coin_price WHERE sign IN (SELECT sign FROM coin WHERE account_id IN temp.visible)")?;
    let list = read.query_map([], |r| {
        let sign: String = r.get(0)?;
        let before = before.query_row(params![sign, today], |b| b.get(0)).optional()?;
        Ok((sign, Coin { name: r.get(1)?, price: r.get(2)?, before, at: r.get(3)? }))
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Sends the new revision after every change, so that other devices fetch it.
/// It stops with the session, and the page then learns that it is signed out.
pub async fn events(Shared(app): Shared<App>, caller: Caller) -> Result<impl IntoResponse> {
    let (changes, endings) = (app.changes(), app.endings());
    // One that ended before this began to listen would go unnoticed.
    if !auth::is_in(&app, &caller) {
        return Err(Error::SignedOut);
    }
    let news = stream::unfold((app, caller, changes, endings), |(app, caller, mut changes, mut endings)| async move {
        let rev = loop {
            let rev = tokio::select! {
                change = changes.recv() => match change {
                    Ok(rev) => Some(rev),
                    // Whoever fell behind asks for everything since its own revision anyway.
                    Err(RecvError::Lagged(_)) => Some(0),
                    Err(RecvError::Closed) => return None,
                },
                _ = endings.changed() => None,
            };
            if !auth::is_in(&app, &caller) {
                // The page asks at once whether it is out, and by then the
                // answer to a new password has to be there with its cookie.
                let _turn = app.sign_in_turn.lock().await;
                return None;
            }
            if let Some(rev) = rev {
                break rev;
            }
        };
        Some((Ok::<_, Infallible>(Event::default().data(rev.to_string())), (app, caller, changes, endings)))
    });
    // nginx collects answers before it passes them on, unless this header asks it not to.
    Ok(([("x-accel-buffering", "no")], Sse::new(news).keep_alive(KeepAlive::default())))
}

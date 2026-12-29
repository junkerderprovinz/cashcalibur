use std::collections::BTreeMap;
use std::convert::Infallible;

use axum::Json;
use axum::extract::{Extension, Query, State as Shared};
use axum::response::sse::{Event, KeepAlive};
use axum::response::{IntoResponse, Sse};
use futures_util::stream;
use jiff::civil::Date;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::broadcast::error::RecvError;

use crate::app::App;
use crate::auth::{self, Caller, Who};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::{accounts, backups, bookings, categories, contracts, crossings, goals, loans, people, pot, projects, rates, recurring, rules, shares, ways};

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
    crossings: Vec<crossings::Crossing>,
    banks: Vec<Bank>,
    categories: Vec<categories::Category>,
    contracts: Vec<contracts::Contract>,
    candidates: Vec<contracts::Contract>,
    rules: Vec<rules::Rule>,
    goals: Vec<goals::Goal>,
    loans: Vec<loans::Loan>,
    projects: Vec<projects::Project>,
    positions: Vec<shares::Position>,
    coins: BTreeMap<String, Coin>,
    upcoming: Vec<recurring::Expected>,
    worth: Vec<accounts::Worth>,
    people: Vec<people::Person>,
    offers: Vec<people::Offer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pot: Option<pot::Pot>,
    prefs: BTreeMap<String, Value>,
    ki: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backups: Option<backups::Settings>,
    /// The bank whose consent waits for this person to confirm it.
    #[serde(skip_serializing_if = "Option::is_none")]
    consent: Option<String>,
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
    of(&*app.read(who)?, who, since, app.today())
}

/// The state out of a database that `app::scope` has prepared for this person.
pub fn of(db: &Connection, who: &Who, since: i64, today: Date) -> Result<State> {
    let rev = db.query_row("SELECT rev FROM clock", [], |r| r.get(0))?;
    // The change this answers may have been about the name.
    let (name, fresh_from): (_, i64) = db.query_row("SELECT name, fresh_from FROM person WHERE id = ?", [who.person], |r| Ok((r.get(0)?, r.get(1)?)))?;
    // A restored backup can be behind what a client knows.
    let full = since <= 0 || since < fresh_from || since > rev;
    let since = if full { -1 } else { since };
    let contracts = contracts::list(db, today)?;
    Ok(State {
        rev,
        full,
        today,
        currency: rates::main(db)?,
        person: Person { id: Id(who.person), name, owner: who.owner },
        bookings: bookings::since(db, since)?,
        gone: if full { vec![] } else { bookings::gone_since(db, since)? },
        accounts: accounts::list(db)?,
        crossings: crossings::list(db)?,
        banks: banks(db)?,
        categories: categories::list(db)?,
        candidates: recurring::candidates(db, today)?.into_iter().map(|c| c.into_contract(db)).collect::<Result<_>>()?,
        rules: rules::list(db)?,
        goals: goals::list(db, today)?,
        loans: loans::list(db)?,
        projects: projects::list(db)?,
        positions: shares::positions(db, today)?,
        coins: coins(db)?,
        upcoming: recurring::upcoming(db, &contracts, today)?,
        contracts,
        worth: accounts::worth(db, today)?,
        people: people::everybody(db)?,
        offers: people::offers(db)?,
        pot: pot::of(db, who)?,
        prefs: people::prefs(db, who)?,
        ki: people::ki(db, who)?,
        backups: if who.owner { Some(backups::settings(db)?) } else { None },
        consent: ways::enable::waiting(db, who)?,
        locked: auth::password_set(db)?,
    })
}

fn banks(db: &Connection) -> Result<Vec<Bank>> {
    let mut read = db.prepare(
        "SELECT name, way, valid_until, synced_at, trouble, loading, refusals >= ? FROM bank
         WHERE holder = (SELECT person_id FROM temp.me) ORDER BY id",
    )?;
    let list = read.query_map([ways::fints::TRIES], |r| {
        Ok(Bank { name: r.get(0)?, via: r.get(1)?, until: r.get(2)?, synced: r.get(3)?, trouble: r.get(4)?, loading: r.get(5)?, given_up: r.get(6)? })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

fn coins(db: &Connection) -> Result<BTreeMap<String, Coin>> {
    let mut read = db.prepare("SELECT sign, name, price, at FROM coin_price WHERE sign IN (SELECT sign FROM coin WHERE account_id IN temp.visible)")?;
    let list = read.query_map([], |r| Ok((r.get(0)?, Coin { name: r.get(1)?, price: r.get(2)?, at: r.get(3)? })))?;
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

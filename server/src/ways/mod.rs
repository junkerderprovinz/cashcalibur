//! The ways in which accounts come from outside. Every way turns what the user
//! typed into an access, and an access into a delivery.

mod address;
mod exchanges;
pub mod fints;
mod simplefin;

use axum::Json;
use axum::extract::{Extension, Path, State};
use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::accounts::tie_payouts;
use crate::app::{App, show_accounts};
use crate::auth::Who;
use crate::calendar::{day_of, days_later, month};
use crate::commands::Answer;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::intake::{self, Statement};
use crate::outside::Outside;
use crate::{prices, rates};

/// How far a fetch reaches back behind the last one, for bookings a bank
/// enters late.
const OVERLAP: i32 = 14;

#[derive(Default)]
pub struct Delivery {
    pub accounts: Vec<Delivered>,
    /// When the user has to allow the access again.
    pub valid_until: Option<Date>,
    /// The access to use from now on, for services that hand out a new one.
    pub access: Option<Value>,
}

#[derive(Default)]
pub struct Delivered {
    /// What the service calls this account. It has to stay the same.
    pub reference: String,
    pub name: String,
    pub iban: Option<String>,
    /// `giro`, `sparen`, `depot` or `krypto`, where the service says so.
    pub kind: Option<&'static str>,
    /// Three letters. Amounts and prices are in this currency. Empty where an
    /// account holds nothing but coins.
    pub currency: String,
    /// The public address of a wallet.
    pub address: Option<String>,
    pub statement: Statement,
    pub holdings: Option<Vec<Holding>>,
    /// Signs and pieces, such as BTC and 0.5. Money that lies on an exchange is
    /// among them as EUR or USD.
    pub coins: Option<Vec<(String, f64)>>,
}

pub struct Holding {
    pub isin: String,
    pub name: String,
    pub pieces: f64,
    pub price: f64,
    /// What one piece cost on average.
    pub paid: Option<f64>,
}

type Fields = Map<String, Value>;

/// Turns what the user typed into what is kept to come back with.
async fn open(outside: &Outside, way: &str, fields: Fields) -> Result<Value> {
    match way {
        "address" => address::open(&fields),
        "simplefin" => simplefin::open(outside, &fields).await,
        _ => exchanges::open(way, &fields),
    }
}

/// Gets everything since a day, or as much as there is.
async fn fetch(outside: &Outside, way: &str, access: &Value, since: Option<Date>) -> Result<Delivery> {
    match way {
        "address" => address::fetch(outside, access).await,
        "simplefin" => simplefin::fetch(outside, access, since).await,
        _ => exchanges::fetch(outside, way, access).await,
    }
}

/// A field the user has to fill in.
fn typed<'a>(fields: &'a Fields, name: &str) -> Result<&'a str> {
    fields.get(name).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).ok_or(Error::Invalid("field_missing"))
}

#[derive(Deserialize)]
pub struct Connect {
    #[serde(default)]
    since: i64,
    way: String,
    /// What the bank is called here.
    name: String,
    fields: Fields,
}

pub async fn connect(State(app): State<App>, Extension(who): Extension<Who>, Json(new): Json<Connect>) -> Result<Json<Answer>> {
    who.must_own()?;
    let access = open(&app.outside, &new.way, new.fields).await?;
    let delivery = fetch(&app.outside, &new.way, &access, None).await?;
    let name = keep(&app, &who, &new.way, &new.name, access, delivery).await?;
    Answer::new(&app, &who, new.since, json!(name))
}

/// Writes a new connection down with what it delivered. Returns the name it
/// got.
async fn keep(app: &App, who: &Who, way: &str, name: &str, access: Value, delivery: Delivery) -> Result<String> {
    ready(app, &delivery).await?;
    app.write(who, |db| {
        let (bank, name) = place(db, way, name, &delivery)?;
        db.execute("DELETE FROM no_account WHERE bank_id = ?", [bank])?;
        db.execute("UPDATE bank SET access = ? WHERE id = ?", params![app.vault.seal(&access)?, bank])?;
        deliver(app, db, bank, delivery)?;
        Ok(name)
    })
}

/// The bank a connection belongs to. One that knows none of its accounts is
/// another login at the same bank and gets a number. Addresses need no login, so
/// they all lie together.
fn place(db: &Connection, way: &str, name: &str, delivery: &Delivery) -> Result<(Id, String)> {
    let base = name.trim();
    if base.is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    for number in 1.. {
        let name = if number == 1 { base.to_owned() } else { format!("{base} {number}") };
        let known: Option<(Id, String)> = db.query_row("SELECT id, way FROM bank WHERE name = ?", [&name], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let Some((bank, its_way)) = known else {
            db.execute("INSERT INTO bank (name, way) VALUES (?, ?)", params![name, way])?;
            return Ok((Id(db.last_insert_rowid()), name));
        };
        for account in &delivery.accounts {
            if its_way == way && (way == "address" || find(db, bank, account)?.is_some()) {
                return Ok((bank, name));
            }
        }
    }
    Err(Error::NotFound)
}

fn find(db: &Connection, bank: Id, account: &Delivered) -> Result<Option<Id>> {
    let sql = "SELECT a.id FROM account a JOIN bank k ON k.id = ?1
               WHERE (a.bank_id = k.id OR a.bank_id IS NULL AND a.bank_name = k.name) AND a.bank_ref = ?2 OR a.iban = ?3
               ORDER BY a.bank_ref IS ?2 DESC LIMIT 1";
    Ok(db.query_row(sql, params![bank, account.reference, account.iban], |r| r.get(0)).optional()?)
}

#[derive(Deserialize)]
pub struct Since {
    #[serde(default)]
    since: i64,
}

pub async fn fetch_now(State(app): State<App>, Extension(who): Extension<Who>, Path(name): Path<String>, Json(known): Json<Since>) -> Result<Json<Answer>> {
    who.must_own()?;
    // A client that hangs up must not keep the outcome from being written down,
    // or the next fetch would send a wrong PIN again.
    let work = tokio::spawn({
        let app = app.clone();
        async move { refresh(&app, &name).await }
    });
    work.await??;
    Answer::new(&app, &who, known.since, Value::Null)
}

/// Fetches what is new at a bank. What goes wrong is also kept with the bank,
/// for whoever opens the app later.
pub async fn refresh(app: &App, name: &str) -> Result {
    let way: String = app.db().query_row("SELECT way FROM bank WHERE name = ?", [name], |r| r.get(0))?;
    // Held until the outcome is written down.
    let _turn = if way == "fints" { Some(app.fints.turn()?) } else { None };
    let (access, synced, trouble): (Vec<u8>, Option<Timestamp>, Option<String>) = {
        let sql = "SELECT access, synced_at, trouble FROM bank WHERE name = ?";
        app.db().query_row(sql, [name], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
    };
    let since = reach(synced);
    let access = if way == "address" { address::known(&app.db(), name)? } else { app.vault.unseal(&access)? };
    let fetched = match way.as_str() {
        "fints" => match trouble.as_deref().and_then(fints::needs_user) {
            Some(e) => return Err(e),
            None => fints::fetch(app, &access, since).await,
        },
        way => fetch(&app.outside, way, &access, since).await,
    };
    let done = async { arrive(app, name, fetched?).await };
    if let Err(e) = done.await {
        app.write(&Who::owner(), |db| {
            db.execute("UPDATE bank SET trouble = ? WHERE name = ?", params![Error::code(&e), name])?;
            Ok(())
        })?;
        return Err(e);
    }
    Ok(())
}

/// The day to fetch from.
fn reach(synced: Option<Timestamp>) -> Option<Date> {
    synced.map(|at| days_later(day_of(at), -OVERLAP))
}

/// Writes down what a connected bank delivered.
async fn arrive(app: &App, name: &str, delivery: Delivery) -> Result {
    ready(app, &delivery).await?;
    app.write(&Who::owner(), |db| {
        let bank = db.query_row("SELECT id FROM bank WHERE name = ?", [name], |r| r.get(0))?;
        deliver(app, db, bank, delivery)
    })
}

/// Has the rates at hand before foreign money is written down, and the prices
/// of coins that are new here.
async fn ready(app: &App, delivery: &Delivery) -> Result {
    let main = rates::main(&app.db())?;
    if delivery.accounts.iter().any(|a| !a.currency.is_empty() && a.currency != main) {
        rates::refresh(app).await?;
    }
    let signs = delivery.accounts.iter().flat_map(|a| a.coins.iter().flatten()).map(|c| c.0.clone()).collect();
    if let Err(e) = prices::meet(app, signs).await {
        tracing::warn!("prices of new coins: {}", e.code());
    }
    Ok(())
}

fn deliver(app: &App, db: &Connection, bank: Id, delivery: Delivery) -> Result {
    for account in delivery.accounts {
        let skip = "SELECT EXISTS (SELECT 1 FROM no_account WHERE bank_id = ? AND bank_ref = ?)";
        if !db.query_row(skip, params![bank, account.reference], |r| r.get(0))? {
            take(app, db, bank, account)?;
        }
    }
    if let Some(access) = delivery.access {
        db.execute("UPDATE bank SET access = ? WHERE id = ?", params![app.vault.seal(&access)?, bank])?;
    }
    db.execute(
        "UPDATE bank SET synced_at = ?, trouble = NULL, valid_until = coalesce(?, valid_until) WHERE id = ?",
        params![Timestamp::now(), delivery.valid_until, bank],
    )?;
    Ok(())
}

fn take(app: &App, db: &Connection, bank: Id, mut new: Delivered) -> Result {
    if new.currency.is_empty() {
        new.currency = rates::main(db)?;
    }
    let id = match find(db, bank, &new)? {
        Some(id) => id,
        // A depot that never held anything.
        None if new.holdings.as_ref().is_some_and(Vec::is_empty) && new.statement.balance.is_none() => return Ok(()),
        None => {
            rates::settle(db, &new.currency)?;
            db.execute("INSERT INTO account (name, kind, currency) VALUES (?, ?, ?)", params![new.name.trim(), new.kind, new.currency])?;
            Id(db.last_insert_rowid())
        }
    };
    db.execute(
        "UPDATE account SET bank_id = ?1, bank_name = (SELECT name FROM bank WHERE id = ?1), bank_ref = ?2, iban = coalesce(?3, iban), address = ?4 WHERE id = ?5",
        params![bank, new.reference, new.iban, new.address, id],
    )?;
    show_accounts(db)?;
    let factor = rates::factor(db, &new.currency)?;
    intake::take(db, id, &converted(new.statement, factor))?;
    if let Some(holdings) = new.holdings {
        hold(db, id, holdings, factor, app.today())?;
    }
    if let Some(coins) = new.coins {
        db.execute("DELETE FROM coin WHERE account_id = ?", [id])?;
        for (sign, amount) in coins.into_iter().filter(|c| c.1 > 0.0) {
            db.execute("INSERT INTO coin VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET amount = amount + ?3", params![id, sign, amount])?;
        }
        // Trading leaves crumbs behind that nobody can sell.
        let crumbs = "DELETE FROM coin WHERE account_id = ? AND amount * (SELECT price FROM coin_price WHERE sign = coin.sign) < 0.01";
        db.execute(crumbs, [id])?;
    }
    remember_worth(db, app.today())
}

fn converted(mut statement: Statement, factor: f64) -> Statement {
    if factor != 1.0 {
        let convert = |cents: i64| (cents as f64 * factor).round() as i64;
        for entry in &mut statement.entries {
            entry.raw = Some(entry.amount);
            entry.amount = convert(entry.amount);
        }
        statement.balance = statement.balance.map(|(day, balance)| (day, convert(balance)));
    }
    statement
}

fn hold(db: &Connection, account: Id, holdings: Vec<Holding>, factor: f64, today: Date) -> Result {
    let kept: Vec<String> = holdings.iter().map(|h| h.isin.clone()).collect();
    db.execute("DELETE FROM holding WHERE account_id = ? AND isin NOT IN (SELECT value FROM json_each(?))", params![account, serde_json::to_string(&kept)?])?;
    for h in holdings {
        prices::note(db, &h.isin, today, h.price * factor)?;
        db.execute(
            "INSERT INTO holding (account_id, isin, name, pieces, price, paid) VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT (account_id, isin) DO UPDATE SET name = excluded.name, pieces = excluded.pieces, price = excluded.price, paid = coalesce(excluded.paid, paid)",
            params![account, h.isin, h.name, h.pieces, h.price * factor, h.paid.map(|p| p * factor)],
        )?;
    }
    tie_payouts(db)
}

/// Writes down what coins and shares are worth, so that the past keeps its
/// value when prices move on.
pub fn remember_worth(db: &Connection, today: Date) -> Result {
    db.execute(
        // An account that was sold out is worth nothing from this month on.
        "INSERT OR REPLACE INTO worth
         SELECT account_id, ?, CAST(round(sum(value) * 100) AS INTEGER) FROM (
             SELECT account_id, pieces * price AS value FROM holding
             UNION ALL SELECT c.account_id, c.amount * p.price FROM coin c JOIN coin_price p ON p.sign = c.sign
             UNION ALL SELECT account_id, 0 FROM worth
         ) GROUP BY account_id",
        [month(today)],
    )?;
    Ok(())
}

/// Ends a connection. Its accounts stay with their bookings and are kept by
/// hand from then on.
pub fn drop_bank(db: &Connection, who: &Who, name: &str) -> Result {
    who.must_own()?;
    if db.execute("DELETE FROM bank WHERE name = ?", [name])? == 0 { Err(Error::NotFound) } else { Ok(()) }
}

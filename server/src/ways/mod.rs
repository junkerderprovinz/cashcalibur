//! The ways in which accounts come from outside. Every way turns what the user
//! typed into an access, and an access into a delivery.

mod address;
mod akahu;
pub mod enable;
mod exchanges;
pub mod fints;
mod lunchflow;
mod monobank;
mod pluggy;
mod simplefin;
mod snaptrade;
mod up;

use axum::Json;
use axum::extract::{Extension, Path, State};
use jiff::civil::Date;
use jiff::{Span, Timestamp, ToSpan};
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
use crate::intake::{self, Entry, Origin, Statement};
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
    /// What keeps a part of the accounts away while the others came.
    pub trouble: Option<&'static str>,
    /// There is more to fetch, but the service wants to be left alone for a
    /// minute first.
    pub more: bool,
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
    /// What lies in the same account in other currencies.
    pub foreign: Vec<Foreign>,
    /// Signs and pieces, such as BTC and 0.5. Money that lies on an exchange is
    /// among them as EUR or USD.
    pub coins: Option<Vec<(String, f64)>>,
}

impl Delivered {
    /// The part of this account that is kept in a currency.
    fn part(&mut self, currency: &str) -> &mut Statement {
        if currency == self.currency { &mut self.statement } else { &mut self.abroad(currency).statement }
    }

    /// Where shares priced in a currency go.
    fn lay(&mut self, currency: &str) -> &mut Vec<Holding> {
        if currency == self.currency { self.holdings.get_or_insert_default() } else { &mut self.abroad(currency).holdings }
    }

    fn abroad(&mut self, currency: &str) -> &mut Foreign {
        let at = self.foreign.iter().position(|f| f.currency == currency).unwrap_or(self.foreign.len());
        if at == self.foreign.len() {
            self.foreign.push(Foreign { currency: currency.to_owned(), statement: Statement::default(), holdings: vec![] });
        }
        &mut self.foreign[at]
    }
}

pub struct Foreign {
    pub currency: String,
    pub statement: Statement,
    pub holdings: Vec<Holding>,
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
        "lunchflow" => kept(&fields, &["key"]),
        "snaptrade" => kept(&fields, &["client", "key"]),
        "akahu" => kept(&fields, &["app", "user"]),
        "pluggy" => kept(&fields, &["client", "secret", "item"]),
        "up" | "monobank" => kept(&fields, &["token"]),
        _ => exchanges::open(way, &fields),
    }
}

/// Gets everything since a day, or as much as there is.
async fn fetch(app: &App, way: &str, access: &Value, since: Option<Date>) -> Result<Delivery> {
    let outside = &app.outside;
    match way {
        "address" => address::fetch(outside, access).await,
        "simplefin" => simplefin::fetch(outside, access, since).await,
        "lunchflow" => lunchflow::fetch(outside, access, since).await,
        "snaptrade" => snaptrade::fetch(outside, access, since).await,
        "enable" => enable::fetch(app, access, since).await,
        "fints" => fints::fetch(app, access, since).await,
        "akahu" => akahu::fetch(outside, access, since).await,
        "pluggy" => pluggy::fetch(outside, access, since).await,
        "up" => up::fetch(outside, access, since).await,
        "monobank" => monobank::fetch(outside, access, since).await,
        _ => exchanges::fetch(outside, way, access).await,
    }
}

/// A field the user has to fill in.
fn typed<'a>(fields: &'a Fields, name: &str) -> Result<&'a str> {
    fields.get(name).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).ok_or(Error::Invalid("field_missing"))
}

/// The access of a service that takes the same keys every time.
fn kept(fields: &Fields, names: &[&str]) -> Result<Value> {
    names.iter().map(|name| Ok(((*name).to_owned(), json!(typed(fields, name)?)))).collect::<Result<Fields>>().map(Value::Object)
}

fn secret<'a>(access: &'a Value, name: &str) -> &'a str {
    access[name].as_str().unwrap_or_default()
}

/// Dates a balance that is as of this moment. Where the bank is a time zone
/// ahead, a booking it already contains can be from tomorrow.
fn standing(entries: &[Entry], cents: i64) -> Option<(Date, i64)> {
    let today = day_of(Timestamp::now());
    Some((entries.iter().map(|e| e.day).max().map_or(today, |last| last.max(today)), cents))
}

/// The day it is over there at that moment.
fn day_in(zone: &str, at: Timestamp) -> Date {
    at.in_tz(zone).map_or_else(|_| day_of(at), |there| there.date())
}

/// Many banks can hang on one key, and all of them have a Checking.
fn titled(bank: &str, account: &str, several: bool) -> String {
    if several && !account.starts_with(bank) { format!("{bank} {account}") } else { account.to_owned() }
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
    let delivery = fetch(&app, &new.way, &access, None).await?;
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
        for account in &delivery.accounts {
            if let Some(id) = find(db, bank, account)? {
                // One that was archived while its bank stayed connected keeps its place, unless its address was typed in again.
                db.execute("UPDATE account SET archived = 0 WHERE id = ? AND (bank_id IS NOT ? OR ?)", params![id, bank, way == "address"])?;
            }
        }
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
    let (access, synced, trouble, restored): (Option<Vec<u8>>, Option<Timestamp>, Option<String>, i64) = {
        let sql = "SELECT access, synced_at, trouble, (SELECT fresh_from FROM person WHERE owner) FROM bank WHERE name = ?";
        app.db().query_row(sql, [name], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
    };
    if way == "fints"
        && let Some(e) = trouble.as_deref().and_then(fints::needs_user)
    {
        return Err(e);
    }
    let access = if way == "address" { address::known(&app.db(), name)? } else { app.vault.unseal(&access.ok_or(Error::Upstream("access_missing"))?)? };
    let done = async { arrive(app, name, restored, fetch(app, &way, &access, reach(synced)).await?).await };
    if let Err(e) = done.await {
        app.write(&Who::owner(), |db| {
            // A bank that has had enough counts its fetches by the day.
            let code = e.code();
            let wait = if matches!(code, "fetches_used" | "service_busy") { 6.hours() } else { 1.hour() };
            let due = db.query_row("SELECT due_at FROM bank WHERE name = ?", [name], |r| r.get(0))?;
            db.execute("UPDATE bank SET trouble = ?, due_at = ?, loading = 0 WHERE name = ?", params![code, after_trouble(due, wait), name])?;
            Ok(())
        })?;
        return Err(e);
    }
    Ok(())
}

/// When to come back after trouble. A try by hand does not push back a turn
/// that is still ahead.
fn after_trouble(due: Option<Timestamp>, wait: Span) -> Timestamp {
    let now = Timestamp::now();
    due.filter(|due| *due > now).map_or(now + wait, |due| due.min(now + wait))
}

/// The day to fetch from.
fn reach(synced: Option<Timestamp>) -> Option<Date> {
    synced.map(|at| days_later(day_of(at), -OVERLAP))
}

/// Writes down what a connected bank delivered. `restored` is the owner's
/// `fresh_from` when the fetch began. If a backup has been put in place since, the
/// delivery would hide the time between the two, so only a new access stays.
async fn arrive(app: &App, name: &str, restored: i64, delivery: Delivery) -> Result {
    ready(app, &delivery).await?;
    app.write(&Who::owner(), |db| {
        let (bank, now): (Id, i64) =
            db.query_row("SELECT id, (SELECT fresh_from FROM person WHERE owner) FROM bank WHERE name = ?", [name], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if now != restored {
            if let Some(access) = delivery.access.filter(|_| !delivery.more) {
                db.execute("UPDATE bank SET access = ?, trouble = NULL WHERE id = ?", params![app.vault.seal(&access)?, bank])?;
            }
            return Ok(());
        }
        deliver(app, db, bank, delivery)
    })
}

/// Forgets how far a bank that delivers in steps has come, because a restore has
/// taken the steps away. It answers once a minute, and may just have.
pub fn start_over(app: &App, db: &Connection) -> Result {
    let mut read = db.prepare("SELECT id, access FROM bank WHERE way = 'monobank' AND access IS NOT NULL")?;
    let banks = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(Id, Vec<u8>)>>>()?;
    for (bank, access) in banks {
        let mut access: Fields = app.vault.unseal(&access)?;
        access.remove("left");
        db.execute("UPDATE bank SET access = ?, due_at = ? WHERE id = ?", params![app.vault.seal(&access)?, Timestamp::now() + 61.seconds(), bank])?;
    }
    Ok(())
}

/// Has the rates at hand before foreign money is written down, and the prices
/// of coins that are new here.
async fn ready(app: &App, delivery: &Delivery) -> Result {
    let main = rates::main(&app.db())?;
    let mut used: Vec<&str> = delivery.accounts.iter().flat_map(|a| a.foreign.iter().map(|f| f.currency.as_str()).chain([a.currency.as_str()])).collect();
    used.retain(|c| !c.is_empty() && *c != main);
    if !used.is_empty() {
        rates::refresh(app).await?;
    }
    if used.contains(&"UAH") {
        rates::hryvnia(app).await?;
    }
    let signs = delivery.accounts.iter().flat_map(|a| a.coins.iter().flatten()).map(|c| c.0.clone()).collect();
    if let Err(e) = prices::meet(app, signs).await {
        tracing::warn!("prices of new coins: {}", e.code());
    }
    Ok(())
}

fn deliver(app: &App, db: &Connection, bank: Id, delivery: Delivery) -> Result {
    let mut trouble = delivery.trouble;
    for account in delivery.accounts {
        let skip = "SELECT EXISTS (SELECT 1 FROM no_account WHERE bank_id = ? AND bank_ref = ?)";
        if !db.query_row(skip, params![bank, account.reference], |r| r.get(0))? {
            match take(app, db, bank, account) {
                // Without a rate for its currency only this account stays away.
                Err(Error::Upstream(code)) => trouble = Some(code),
                other => other?,
            }
        }
    }
    if let Some(access) = delivery.access {
        db.execute("UPDATE bank SET access = ? WHERE id = ?", params![app.vault.seal(&access)?, bank])?;
    }
    // An account that stayed away needs everything since the last time all came.
    let whole = !delivery.more && trouble.is_none_or(|t| t == "currency_unknown");
    // Most banks allow four fetches a day without the user.
    let wait = if delivery.more { 61.seconds() } else { 6.hours() };
    let now = Timestamp::now();
    let due = match trouble {
        Some(_) => after_trouble(db.query_row("SELECT due_at FROM bank WHERE id = ?", [bank], |r| r.get(0))?, wait),
        None => now + wait,
    };
    db.execute(
        "UPDATE bank SET synced_at = iif(?1, ?2, synced_at), loading = ?3, due_at = ?4, trouble = ?5, valid_until = coalesce(?6, valid_until) WHERE id = ?7",
        params![whole, now, delivery.more, due, trouble, delivery.valid_until, bank],
    )?;
    Ok(())
}

fn take(app: &App, db: &Connection, bank: Id, mut new: Delivered) -> Result {
    if new.currency.is_empty() {
        new.currency = rates::main(db)?;
    }
    let known = find(db, bank, &new)?;
    if known.is_none() {
        // A depot that never held anything.
        if new.holdings.as_ref().is_some_and(Vec::is_empty) && new.statement.balance.is_none() {
            return Ok(());
        }
        rates::settle(db, &new.currency)?;
    }
    let factor = rates::factor(db, &new.currency)?;
    let mut statement = converted(new.statement, factor);
    let mut holdings = new.holdings.map(|list| priced(list, factor));
    for part in new.foreign {
        let factor = rates::factor(db, &part.currency)?;
        let other = converted(part.statement, factor);
        statement.entries.extend(other.entries);
        if let (Some((day, here)), Some((other, there))) = (&mut statement.balance, other.balance) {
            (*day, *here) = (other.max(*day), *here + there);
        }
        if let Some(list) = &mut holdings {
            list.extend(priced(part.holdings, factor));
        }
    }
    let id = match known {
        Some(id) => id,
        None => {
            db.execute("INSERT INTO account (name, kind, currency) VALUES (?, ?, ?)", params![new.name.trim(), new.kind, new.currency])?;
            Id(db.last_insert_rowid())
        }
    };
    db.execute(
        "UPDATE account SET bank_id = ?1, bank_name = (SELECT name FROM bank WHERE id = ?1), bank_ref = ?2, iban = coalesce(?3, iban), address = ?4 WHERE id = ?5",
        params![bank, new.reference, new.iban, new.address, id],
    )?;
    show_accounts(db)?;
    intake::take(db, id, &statement, &Origin::Bank)?;
    if let Some(holdings) = holdings {
        hold(db, id, holdings, app.today())?;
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

pub fn converted(mut statement: Statement, factor: f64) -> Statement {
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

fn priced(holdings: Vec<Holding>, factor: f64) -> Vec<Holding> {
    holdings.into_iter().map(|h| Holding { price: h.price * factor, paid: h.paid.map(|p| p * factor), ..h }).collect()
}

/// Makes one position out of several lots of the same share.
fn joined(holdings: Vec<Holding>) -> Vec<Holding> {
    let mut list: Vec<Holding> = vec![];
    for new in holdings {
        let Some(known) = list.iter_mut().find(|h| h.isin == new.isin) else {
            list.push(new);
            continue;
        };
        let pieces = known.pieces + new.pieces;
        let mean = |a: f64, b: f64| if pieces == 0.0 { a } else { (a * known.pieces + b * new.pieces) / pieces };
        let (price, paid) = (mean(known.price, new.price), known.paid.zip(new.paid).map(|(a, b)| mean(a, b)));
        (known.pieces, known.price, known.paid) = (pieces, price, paid);
    }
    list
}

fn hold(db: &Connection, account: Id, holdings: Vec<Holding>, today: Date) -> Result {
    let holdings = joined(holdings);
    let kept: Vec<String> = holdings.iter().map(|h| h.isin.clone()).collect();
    db.execute("DELETE FROM holding WHERE account_id = ? AND isin NOT IN (SELECT value FROM json_each(?))", params![account, serde_json::to_string(&kept)?])?;
    for h in holdings {
        prices::note(db, &h.isin, today, h.price)?;
        db.execute(
            "INSERT INTO holding (account_id, isin, name, pieces, price, paid) VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT (account_id, isin) DO UPDATE SET name = excluded.name, pieces = excluded.pieces, price = excluded.price, paid = coalesce(excluded.paid, paid)",
            params![account, h.isin, h.name, h.pieces, h.price, h.paid],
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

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
pub mod simplefin;
mod snaptrade;
mod up;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Json;
use axum::extract::{Extension, Path, State};
use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio::sync::{OwnedMutexGuard, Semaphore};

use crate::app::{App, show_accounts};
use crate::auth::{Who, digest};
use crate::calendar::{day_of, days_later, month};
use crate::commands::Answer;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::intake::{self, Entry, Origin, Statement};
use crate::limits::cut;
use crate::sorting::Sorter;
use crate::{accounts, bookings, prices, rates, settings, shares, sorts};

/// How far a fetch reaches back behind the last one, for bookings a bank
/// enters late.
const OVERLAP: i32 = 14;

/// How long a bank may take to deliver, however many pages it has.
const PATIENCE: Duration = Duration::from_secs(30 * 60);

/// How many banks of one person are fetched at the same time. The others wait.
const AT_ONCE: usize = 4;

/// More than this no household has at one bank, and it is not looked at.
const ACCOUNTS: usize = accounts::TOO_MANY;
const CURRENCIES: usize = 300;
const POSITIONS: usize = 10_000;
const ROWS: usize = 500_000;
const PAGES: usize = 10_000;

/// How many letters of a name and of any other text are kept.
const NAME: usize = 200;
const TEXT: usize = 2000;
/// What a service calls something by is either kept whole or not at all.
const REFERENCE: usize = 500;

/// The setting that holds the revision at which a backup was last put in place.
pub const RESTORED: &str = "restored";

const DAY: SignedDuration = SignedDuration::from_hours(24);

/// Banks that get nothing until the user connects them anew.
const CUT: &str = "(k.access IS NULL AND k.way <> 'address' OR coalesce(k.trouble, '') IN ('access_missing', 'access_expired', 'access_refused',
    'pin_wrong', 'access_locked', 'confirm_needed', 'product_missing', 'product_refused', 'enable_missing'))";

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
    /// while first.
    pub more: Option<SignedDuration>,
    /// Every account the access still leads to, where the service says so.
    pub listed: Option<Vec<String>>,
}

impl Delivery {
    /// Takes an account in or remembers what kept it away. What the service
    /// has against the access or the number of questions concerns them all.
    fn add(&mut self, account: Result<Delivered>) -> Result {
        match account {
            Ok(account) => self.accounts.push(account),
            Err(Error::Upstream(code)) if !matches!(code, "access_refused" | "service_busy" | "fetches_used") => self.trouble = Some(code),
            Err(e) => return Err(e),
        }
        Ok(())
    }

    /// Turns down more than somebody can have at a bank, shortens what is too
    /// long to be meant for reading and leaves out days nobody can mean.
    fn within_reason(mut self) -> Result<Delivery> {
        if !self.plausible() {
            return Err(Error::Upstream("service_unclear"));
        }
        self.accounts.iter_mut().for_each(Delivered::shorten);
        self.accounts.iter_mut().for_each(Delivered::drop_odd_days);
        Ok(self)
    }

    fn plausible(&self) -> bool {
        let sum = |count: fn(&Delivered) -> usize| self.accounts.iter().map(count).sum::<usize>();
        self.accounts.len() <= ACCOUNTS
            && self.accounts.iter().all(|a| a.reference.len() <= REFERENCE && a.foreign.len() <= CURRENCIES)
            && sum(|a| a.statement.entries.len() + a.foreign.iter().map(|f| f.statement.entries.len()).sum::<usize>()) <= ROWS
            && sum(|a| a.holdings.iter().chain(a.foreign.iter().map(|f| &f.holdings)).map(Vec::len).sum()) <= POSITIONS
            && sum(|a| a.coins.as_ref().map_or(0, Vec::len)) <= POSITIONS
    }

    /// Nothing but trouble is an error.
    fn checked(self) -> Result<Delivery> {
        match self.trouble {
            Some(code) if self.accounts.is_empty() => Err(Error::Upstream(code)),
            _ => Ok(self),
        }
    }
}

#[derive(Default)]
pub struct Delivered {
    /// What the service calls this account. It has to stay the same.
    pub reference: String,
    pub name: String,
    pub iban: Option<String>,
    /// `giro`, `sparen`, `depot` or `krypto`, where the service says so.
    pub kind: Option<&'static str>,
    /// What it is more exactly. It decides the kind.
    pub sort: Option<&'static str>,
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
    /// Bookings may be missing, so the next fetch asks for the same time again.
    pub gaps: bool,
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

    fn drop_odd_days(&mut self) {
        self.statement.drop_odd_days();
        for part in &mut self.foreign {
            part.statement.drop_odd_days();
        }
    }

    fn shorten(&mut self) {
        shorten(&mut self.name, NAME);
        shorten(&mut self.currency, NAME);
        self.iban.take_if(|iban| iban.len() > NAME);
        self.statement.entries.iter_mut().for_each(shorten_entry);
        self.holdings.iter_mut().flatten().for_each(Holding::shorten);
        for part in &mut self.foreign {
            shorten(&mut part.currency, NAME);
            part.statement.entries.iter_mut().for_each(shorten_entry);
            part.holdings.iter_mut().for_each(Holding::shorten);
        }
        self.coins.iter_mut().flatten().for_each(|(sign, _)| shorten(sign, NAME));
    }
}

fn shorten_entry(entry: &mut Entry) {
    shorten(&mut entry.payee, TEXT);
    shorten(&mut entry.purpose, TEXT);
    entry.iban.take_if(|iban| iban.len() > NAME);
    entry.reference.take_if(|reference| reference.len() > REFERENCE);
}

fn shorten(text: &mut String, most: usize) {
    text.truncate(cut(text, most).len());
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
    /// None where the bank does not know it at the moment.
    pub price: Option<f64>,
    /// What one piece cost on average.
    pub paid: Option<f64>,
}

impl Holding {
    fn shorten(&mut self) {
        shorten(&mut self.isin, NAME);
        shorten(&mut self.name, NAME);
    }
}

/// Keeps a list that comes in pages from going on forever.
#[derive(Default)]
struct Pages(HashSet<Vec<u8>>);

impl Pages {
    /// Called with how many rows are there so far and what names the next page.
    fn turn(&mut self, rows: usize, next: &str) -> Result {
        let further = rows <= ROWS && self.0.len() < PAGES && self.0.insert(digest(next));
        if further { Ok(()) } else { Err(Error::Upstream("service_unclear")) }
    }
}

async fn in_time<T>(limit: Duration, work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(limit, work).await.unwrap_or(Err(Error::Upstream("service_down")))
}

type Fields = Map<String, Value>;

/// Turns what the user typed into what is kept to come back with.
async fn open(app: &App, who: &Who, way: &str, fields: Fields) -> Result<Value> {
    match way {
        "address" => address::open(&fields),
        "simplefin" => simplefin::open(app, who.person, &fields).await,
        "lunchflow" => kept(&fields, &["key"]),
        "snaptrade" => kept(&fields, &["client", "key"]),
        "akahu" => kept(&fields, &["app", "user"]),
        "pluggy" => kept(&fields, &["client", "secret", "item"]),
        "up" | "monobank" => kept(&fields, &["token"]),
        _ => exchanges::open(way, &fields),
    }
}

/// Gets what is new, or as much as there is.
async fn fetch(app: &App, way: &str, access: &Value, reach: &Reach) -> Result<Delivery> {
    in_time(PATIENCE, fetch_all(app, way, access, reach)).await
}

async fn fetch_all(app: &App, way: &str, access: &Value, reach: &Reach) -> Result<Delivery> {
    let outside = &app.outside;
    match way {
        "address" => address::fetch(outside, access).await,
        "simplefin" => simplefin::fetch(outside, access, reach).await,
        "lunchflow" => lunchflow::fetch(outside, access, reach).await,
        "snaptrade" => snaptrade::fetch(outside, access, reach, app.today()).await,
        "enable" => enable::fetch(app, access, reach).await,
        "fints" => fints::fetch(app, access, reach).await,
        "akahu" => akahu::fetch(outside, access, reach).await,
        "pluggy" => pluggy::fetch(outside, access, reach).await,
        "up" => up::fetch(outside, access, reach).await,
        "monobank" => monobank::fetch(outside, access, reach).await,
        _ => exchanges::fetch(outside, way, access).await,
    }
}

/// Knows from when on each account has to be asked for.
pub struct Reach {
    app: App,
    /// None for an access that is new.
    bank: Option<Id>,
    /// When a backup had last been put in place as the fetch began.
    restored: Option<i64>,
}

/// What is here of an account before a fetch.
#[derive(Default)]
pub struct Past {
    known: bool,
    currency: Option<String>,
    /// None asks for everything there is.
    since: Option<Date>,
}

impl Reach {
    fn new(app: &App, db: &Connection, bank: Option<Id>) -> Result<Reach> {
        Ok(Reach { app: app.clone(), bank, restored: settings::read(db, RESTORED)? })
    }

    fn past(&self, reference: &str, iban: Option<&str>) -> Result<Past> {
        let Some(bank) = self.bank else { return Ok(Past::default()) };
        let db = self.app.db();
        let since = |at: Timestamp| days_later(day_of(at), -OVERLAP);
        if unwanted(&db, bank, reference)? {
            return Ok(Past { since: Some(since(Timestamp::now())), ..Past::default() });
        }
        let Some(id) = find(&db, bank, reference, iban)? else { return Ok(Past::default()) };
        let sql = "SELECT currency, synced_at FROM account WHERE id = ?";
        Ok(db.query_row(sql, [id], |r| Ok(Past { known: true, currency: r.get(0)?, since: r.get::<_, Option<Timestamp>>(1)?.map(since) }))?)
    }

    fn since(&self, reference: &str, iban: Option<&str>) -> Result<Option<Date>> {
        Ok(self.past(reference, iban)?.since)
    }

    /// The same for all accounts the bank has here.
    fn oldest(&self) -> Result<Option<Date>> {
        let references = {
            let db = self.app.db();
            let mut read = db.prepare("SELECT bank_ref FROM account WHERE bank_id = ? AND bank_ref IS NOT NULL")?;
            read.query_map([self.bank], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?
        };
        self.earliest(references.iter().map(String::as_str))
    }

    /// From when on a service has to be asked that answers for several accounts
    /// at once.
    fn earliest<'a>(&self, references: impl IntoIterator<Item = &'a str>) -> Result<Option<Date>> {
        let mut list = vec![];
        for reference in references {
            list.push(self.since(reference, None)?);
        }
        Ok(list.into_iter().min().flatten())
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
    let (bank, account) = (cut(bank, NAME), cut(account, NAME));
    if several && !account.starts_with(bank) { format!("{bank} {account}") } else { account.to_owned() }
}

#[derive(Deserialize)]
pub struct Connect {
    #[serde(default)]
    since: i64,
    way: String,
    /// What the bank is called here.
    name: String,
    /// The access is a new one for the bank of that name.
    #[serde(default)]
    renew: bool,
    fields: Fields,
}

pub async fn connect(State(app): State<App>, Extension(who): Extension<Who>, Json(new): Json<Connect>) -> Result<Json<Answer>> {
    let reach = Reach::new(&app, &app.db(), None)?;
    let access = open(&app, &who, &new.way, new.fields).await?;
    let delivery = fetch(&app, &new.way, &access, &reach).await?;
    let name = keep(&reach, &who, &new.way, &new.name, new.renew, access, delivery).await?;
    app.claimed.forget(who.person);
    Answer::new(&app, &who, new.since, json!(name))
}

/// Writes a new connection down with what it delivered. Returns the name it
/// got. After a restore `who` can be somebody else, so then it is dropped.
async fn keep(reach: &Reach, who: &Who, way: &str, name: &str, renew: bool, access: Value, delivery: Delivery) -> Result<String> {
    let app = &reach.app;
    let delivery = ready(app, delivery).await?;
    app.write(who, |db| {
        if settings::read(db, RESTORED)? != reach.restored {
            return Err(Error::NotFound);
        }
        let nameless = exchanges::nameless(way);
        let same = if nameless && !renew { opened_by(app, db, who, way, &access)? } else { None };
        let (bank, name) = match same {
            Some(bank) => bank,
            None => place(db, who, way, name, &delivery.accounts, |bank| match way {
                // Addresses need no login, so they all lie together.
                "address" => Ok(true),
                "fints" if let Some(same) = fints::same_login(app, db, bank, &access)? => Ok(same),
                _ if nameless => Ok(renew || lacks_access(db, bank)?),
                _ => belong(db, bank, &delivery.accounts),
            })?,
        };
        db.execute("DELETE FROM no_account WHERE bank_id = ?", [bank])?;
        db.execute("UPDATE bank SET access = ? WHERE id = ?", params![app.vault.seal(&access)?, bank])?;
        for account in &delivery.accounts {
            if let Some(id) = find(db, bank, &account.reference, account.iban.as_deref())? {
                // One that was archived while its bank stayed connected keeps its place, unless its address was typed in again.
                db.execute("UPDATE account SET archived = 0 WHERE id = ? AND (bank_id IS NOT ? OR ?)", params![id, bank, way == "address"])?;
            }
        }
        deliver(app, db, bank, delivery)?;
        Ok(name)
    })
}

/// Digits that tell several logins at the same bank apart.
const NUMBER: &str = "' 0123456789'";

/// The bank of this person a connection belongs to. If it is none of the same
/// name, it is another login there and gets a number.
fn place(db: &Connection, who: &Who, way: &str, name: &str, accounts: &[Delivered], fits: impl Fn(Id) -> Result<bool>) -> Result<(Id, String)> {
    let base = cut(name.trim(), NAME);
    if base.is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    let sql = format!("SELECT id, name FROM bank WHERE holder = ?3 AND way = ?1 AND rtrim(name, {NUMBER}) = rtrim(?2, {NUMBER}) ORDER BY name <> ?2, id");
    let here = db.prepare(&sql)?.query_map(params![way, base, who.person], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(Id, String)>>>()?;
    for (bank, name) in here {
        if fits(bank)? {
            return Ok((bank, name));
        }
    }
    let taken =
        |name: &str| db.query_row("SELECT EXISTS (SELECT 1 FROM bank WHERE name = ? AND holder = ?)", params![name, who.person], |r| r.get::<_, bool>(0));
    // Accounts that were cut off know what their bank was called.
    let sql = format!(
        "SELECT bank_name FROM account WHERE holder = ?3 AND bank_id IS NULL AND bank_ref IN (SELECT value FROM json_each(?1)) AND rtrim(bank_name, {NUMBER}) = rtrim(?2, {NUMBER})
         AND bank_name NOT IN (SELECT name FROM bank WHERE holder = ?3) ORDER BY bank_name <> ?2 LIMIT 1"
    );
    let known: Option<String> = db.query_row(&sql, params![references(accounts)?, base, who.person], |r| r.get(0)).optional()?;
    let mut name = known.unwrap_or_else(|| base.to_owned());
    let mut number = 1;
    while taken(&name)? {
        number += 1;
        name = format!("{base} {number}");
    }
    db.execute("INSERT INTO bank (holder, name, way) VALUES (?, ?, ?)", params![who.person, name, way])?;
    Ok((Id(db.last_insert_rowid()), name))
}

fn references(accounts: &[Delivered]) -> Result<String> {
    Ok(serde_json::to_string(&accounts.iter().map(|a| &a.reference).collect::<Vec<_>>())?)
}

/// Whether these are the accounts of a bank. Another login can share some of
/// them, but it leaves others out. A bank that is cut off has nothing to lose.
fn belong(db: &Connection, bank: Id, accounts: &[Delivered]) -> Result<bool> {
    let ibans = serde_json::to_string(&accounts.iter().filter_map(|a| a.iban.as_ref()).collect::<Vec<_>>())?;
    let sql = format!(
        "SELECT coalesce(max(came), 0) AND ((SELECT {CUT} FROM bank k WHERE k.id = ?1) OR NOT max(NOT came AND NOT archived)) FROM (
             SELECT archived, coalesce(bank_ref IN (SELECT value FROM json_each(?2)), 0) OR coalesce(iban IN (SELECT value FROM json_each(?3)), 0) AS came
             FROM account WHERE bank_id = ?1)"
    );
    Ok(db.query_row(&sql, params![bank, references(accounts)?, ibans], |r| r.get(0))?)
}

/// The bank this person has connected with this very key.
fn opened_by(app: &App, db: &Connection, who: &Who, way: &str, access: &Value) -> Result<Option<(Id, String)>> {
    let mut read = db.prepare("SELECT id, name, access FROM bank WHERE holder = ? AND way = ? AND access IS NOT NULL")?;
    for bank in read.query_map(params![who.person, way], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, Vec<u8>>(2)?)))? {
        let (id, name, old) = bank?;
        if app.vault.unseal::<Value>(&old)?["key"] == access["key"] {
            return Ok(Some((id, name)));
        }
    }
    Ok(None)
}

/// A bank from a backup comes without its key and takes the next one.
fn lacks_access(db: &Connection, bank: Id) -> Result<bool> {
    Ok(db.query_row("SELECT access IS NULL FROM bank WHERE id = ?", [bank], |r| r.get(0))?)
}

/// The account of the same holder that a bank calls by a reference. Several
/// logins at one bank use the same one for an account they share, only exchanges
/// call theirs the same for everybody.
fn find(db: &Connection, bank: Id, reference: &str, iban: Option<&str>) -> Result<Option<Id>> {
    let sql = format!(
        "SELECT a.id FROM account a JOIN bank k ON k.id = ?1 LEFT JOIN bank o ON o.id = a.bank_id
         WHERE a.holder = k.holder AND (a.iban = ?3 OR a.bank_ref = ?2 AND (a.bank_id = k.id OR a.bank_id IS NULL AND a.bank_name = k.name
               OR a.bank_ref NOT IN ('coins', 'shares') AND rtrim(a.bank_name, {NUMBER}) = rtrim(k.name, {NUMBER}) AND (a.bank_id IS NULL OR o.way = k.way)))
         ORDER BY a.bank_id IS k.id DESC, a.bank_ref IS ?2 DESC, a.bank_name IS k.name DESC LIMIT 1"
    );
    Ok(db.query_row(&sql, params![bank, reference, iban], |r| r.get(0)).optional()?)
}

/// Whether the user has deleted this account of a bank.
fn unwanted(db: &Connection, bank: Id, reference: &str) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM no_account WHERE bank_id = ? AND bank_ref = ?)";
    Ok(db.query_row(sql, params![bank, reference], |r| r.get(0))?)
}

#[derive(Deserialize)]
pub struct Since {
    #[serde(default)]
    since: i64,
}

pub async fn fetch_now(State(app): State<App>, Extension(who): Extension<Who>, Path(name): Path<String>, Json(known): Json<Since>) -> Result<Json<Answer>> {
    let bank = app.read(&who)?.query_row("SELECT id FROM bank WHERE name = ? AND holder = ?", params![name, who.person], |r| r.get(0))?;
    refresh(&app, bank).await?;
    Answer::new(&app, &who, known.since, Value::Null)
}

/// A bank as it was when something began that ends in writing to it. A restore
/// can meanwhile give its number to another one.
#[derive(PartialEq)]
struct Held {
    id: Id,
    way: String,
    name: String,
    /// None for the owner, who may be called something else in a backup.
    holder: Option<Vec<u8>>,
}

impl Held {
    fn read(db: &Connection, id: Id) -> Result<Held> {
        let sql = "SELECT way, b.name, iif(owner, NULL, handle) FROM bank b JOIN person p ON p.id = holder WHERE b.id = ?";
        Ok(db.query_row(sql, [id], |r| Ok(Held { id, way: r.get(0)?, name: r.get(1)?, holder: r.get(2)? }))?)
    }

    /// Writes in the name of whoever holds the bank, unless it is gone.
    fn write<T>(&self, app: &App, change: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let who = holder(&app.db(), self.id)?;
        app.write(&who, |db| {
            let same = holder(db, self.id)?.person == who.person && Held::read(db, self.id)? == *self;
            if same { change(db) } else { Err(Error::NotFound) }
        })
    }
}

/// The fetches under way. They go on when whoever asked for them hangs up, so
/// how many there can be is decided before they begin.
#[derive(Default)]
pub struct Fetches {
    banks: Mutex<HashMap<Id, Arc<tokio::sync::Mutex<()>>>>,
    people: Mutex<HashMap<i64, Arc<Semaphore>>>,
}

impl Fetches {
    fn turn(&self, bank: Id) -> Arc<tokio::sync::Mutex<()>> {
        self.banks.lock().unwrap_or_else(PoisonError::into_inner).entry(bank).or_default().clone()
    }

    fn room(&self, person: i64) -> Arc<Semaphore> {
        let mut people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
        people.entry(person).or_insert_with(|| Arc::new(Semaphore::new(AT_ONCE))).clone()
    }
}

/// Fetches what is new at a bank, or waits for the fetch that is under way there.
/// How that went is kept with the bank.
pub async fn refresh(app: &App, bank: Id) -> Result {
    let turn = app.fetches.turn(bank);
    match turn.clone().try_lock_owned() {
        Ok(turn) => begin(app, bank, turn).await,
        Err(_) => {
            drop(turn.lock().await);
            Ok(())
        }
    }
}

/// The same with a new access, for which a fetch with the old one does not count.
pub async fn refresh_anew(app: &App, bank: Id) -> Result {
    let turn = app.fetches.turn(bank).lock_owned().await;
    begin(app, bank, turn).await
}

async fn begin(app: &App, bank: Id, turn: OwnedMutexGuard<()>) -> Result {
    let person = app.db().query_row("SELECT holder FROM bank WHERE id = ?", [bank], |r| r.get(0))?;
    let room = app.fetches.room(person).acquire_owned().await?;
    let app = app.clone();
    // A client that hangs up must not keep the outcome from being written down,
    // or the next fetch would send a wrong PIN again.
    let work = tokio::spawn(async move {
        let _held = (turn, room);
        fetch_new(&app, bank).await
    });
    work.await?
}

/// What goes wrong is also kept with the bank, for whoever opens the app later.
async fn fetch_new(app: &App, bank: Id) -> Result {
    let (way, person): (String, i64) = app.db().query_row("SELECT way, holder FROM bank WHERE id = ?", [bank], |r| Ok((r.get(0)?, r.get(1)?)))?;
    // Held until the outcome is written down.
    let _turn = if way == "fints" { Some(app.fints.turn(person)?) } else { None };
    let (held, reach, access, trouble): (Held, Reach, Option<Vec<u8>>, Option<String>) = {
        let db = app.db();
        let (access, trouble) = db.query_row("SELECT access, trouble FROM bank WHERE id = ?", [bank], |r| Ok((r.get(0)?, r.get(1)?)))?;
        (Held::read(&db, bank)?, Reach::new(app, &db, Some(bank))?, access, trouble)
    };
    if way == "fints"
        && let Some(e) = trouble.as_deref().and_then(fints::needs_user)
    {
        return Err(e);
    }
    let access = if way == "address" { address::known(&app.db(), bank)? } else { app.vault.unseal(&access.ok_or(Error::Upstream("access_missing"))?)? };
    let done = async { arrive(&reach, &held, fetch(app, &way, &access, &reach).await?).await };
    if let Err(e) = done.await {
        held.write(app, |db| {
            let code = e.code();
            let due = db.query_row("SELECT due_at FROM bank WHERE id = ?", [bank], |r| r.get(0))?;
            let refusal = way == "fints" && matches!(code, "bank_refused" | "service_unclear");
            let due = match code {
                _ if refusal => Timestamp::now() + DAY,
                // A bank that has had enough counts its fetches by the day.
                "fetches_used" | "service_busy" => after_trouble(due, DAY / 4),
                _ => after_trouble(due, DAY / 24),
            };
            db.execute(
                "UPDATE bank SET trouble = ?, due_at = ?, loading = 0, refusals = iif(?, refusals + 1, 0) WHERE id = ?",
                params![code, due, refusal, bank],
            )?;
            Ok(())
        })?;
        return Err(e);
    }
    Ok(())
}

/// Whoever has connected a bank. What it brings is written down in their name.
fn holder(db: &Connection, bank: Id) -> Result<Who> {
    Who::of(db, db.query_row("SELECT holder FROM bank WHERE id = ?", [bank], |r| r.get(0))?)
}

/// When to come back after trouble. A try by hand does not push back a turn
/// that is still ahead.
fn after_trouble(due: Option<Timestamp>, wait: SignedDuration) -> Timestamp {
    let now = Timestamp::now();
    due.filter(|due| *due > now).map_or(now + wait, |due| due.min(now + wait))
}

/// Writes down what a connected bank delivered. After a restore the delivery
/// would hide the time since the backup, so only a new access stays.
async fn arrive(reach: &Reach, held: &Held, delivery: Delivery) -> Result {
    let app = &reach.app;
    let delivery = ready(app, delivery).await?;
    let bank = held.id;
    held.write(app, |db| {
        if settings::read(db, RESTORED)? != reach.restored {
            if let Some(access) = delivery.access.filter(|_| delivery.more.is_none()) {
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
        db.execute(
            "UPDATE bank SET access = ?, due_at = ? WHERE id = ?",
            params![app.vault.seal(&access)?, Timestamp::now() + SignedDuration::from_secs(61), bank],
        )?;
    }
    Ok(())
}

/// Has the rates at hand before foreign money is written down, and the prices
/// of coins that are new here. Where a source is out of reach, the last ones
/// have to do.
async fn ready(app: &App, delivery: Delivery) -> Result<Delivery> {
    let delivery = delivery.within_reason()?;
    let main = rates::main(&app.db())?;
    let mut used: Vec<&str> = currencies(&delivery.accounts).collect();
    used.retain(|c| *c != main);
    if !used.is_empty()
        && let Err(e) = rates::refresh(app, &used).await
    {
        tracing::warn!("rates for a bank: {}", e.code());
    }
    let signs = delivery.accounts.iter().flat_map(|a| a.coins.iter().flatten()).filter(|c| c.1 > 0.0).map(|c| c.0.clone()).collect();
    if let Err(e) = prices::meet(app, signs).await {
        tracing::warn!("prices of new coins: {}", e.code());
    }
    Ok(delivery)
}

/// The currency of every account and of everything else in it.
fn currencies(accounts: &[Delivered]) -> impl Iterator<Item = &str> {
    accounts.iter().flat_map(|a| a.foreign.iter().map(|f| f.currency.as_str()).chain([a.currency.as_str()])).filter(|c| !c.is_empty())
}

fn deliver(app: &App, db: &Connection, bank: Id, delivery: Delivery) -> Result {
    // What else lies in an account only has a say if it is euros.
    let euros = currencies(&delivery.accounts).filter(|c| *c == "EUR");
    let own = delivery.accounts.iter().map(|a| a.currency.as_str()).filter(|c| rates::code(c).as_deref() == Some(c));
    rates::settle(db, own.chain(euros))?;
    let mut trouble = delivery.trouble;
    for account in delivery.accounts {
        if !unwanted(db, bank, &account.reference)? {
            // Without a rate for its currency only this account stays away.
            let left_out = match take(app, db, bank, account) {
                Err(Error::Upstream(code)) => Some(code),
                other => other?,
            };
            trouble = trouble.or(left_out);
        }
    }
    if let Some(listed) = delivery.listed.filter(|l| !l.is_empty()) {
        let sql = "UPDATE account SET bank_id = NULL WHERE bank_id = ? AND bank_ref NOT IN (SELECT value FROM json_each(?))";
        db.execute(sql, params![bank, serde_json::to_string(&listed)?])?;
    }
    if let Some(access) = delivery.access {
        db.execute("UPDATE bank SET access = ? WHERE id = ?", params![app.vault.seal(&access)?, bank])?;
    }
    let whole = delivery.more.is_none() && trouble.is_none_or(|t| t == "currency_unknown");
    // Most banks allow four fetches a day without the user.
    let wait = delivery.more.unwrap_or(DAY / 4);
    let now = Timestamp::now();
    let due = match trouble {
        Some(_) => after_trouble(db.query_row("SELECT due_at FROM bank WHERE id = ?", [bank], |r| r.get(0))?, wait),
        None => now + wait,
    };
    db.execute(
        "UPDATE bank SET synced_at = iif(?1, ?2, synced_at), loading = ?3, due_at = ?4, trouble = ?5, refusals = 0, valid_until = coalesce(?6, valid_until)
         WHERE id = ?7",
        params![whole, now, delivery.more.is_some(), due, trouble, delivery.valid_until, bank],
    )?;
    Ok(())
}

/// Returns what kept a part of the account away.
fn take(app: &App, db: &Connection, bank: Id, mut new: Delivered) -> Result<Option<&'static str>> {
    if new.currency.is_empty() {
        new.currency = rates::main(db)?;
    }
    let known = find(db, bank, &new.reference, new.iban.as_deref())?;
    match known {
        // Another login brings it already.
        Some(id) if elsewhere(db, bank, id)? => return Ok(None),
        // A depot that never held anything.
        None if new.holdings.as_ref().is_some_and(Vec::is_empty) && new.foreign.iter().all(|f| f.holdings.is_empty()) && new.statement.balance.is_none() => {
            return Ok(None);
        }
        _ => {}
    }
    let main = rates::main(db)?;
    let factor = rates::factor(db, &new.currency)?;
    let mut foreign = BTreeMap::from([(new.currency.clone(), factor)]);
    let mut statement = converted(new.statement, &new.currency, factor);
    let mut holdings = new.holdings.map(|list| priced(list, factor));
    let mut trouble = None;
    for part in new.foreign {
        let factor = match rates::factor(db, &part.currency) {
            Err(Error::Upstream(code)) => {
                trouble = Some(code);
                continue;
            }
            other => other?,
        };
        foreign.insert(part.currency.clone(), factor);
        let other = converted(part.statement, &part.currency, factor);
        statement.entries.extend(other.entries);
        if let (Some((day, here)), Some((other, there))) = (&mut statement.balance, other.balance) {
            (*day, *here) = (other.max(*day), *here + there);
        }
        if let Some(list) = &mut holdings {
            list.extend(priced(part.holdings, factor));
        }
    }
    foreign.retain(|currency, _| *currency != main);
    // A currency that is in no list will not turn up later either.
    let gaps = new.gaps || trouble.is_some() && !rates::at_hand(db)?;
    let id = match known {
        Some(id) => id,
        None => {
            db.execute("INSERT INTO account (holder, name, kind) SELECT holder, ?, ? FROM bank WHERE id = ?", params![new.name.trim(), new.kind, bank])?;
            Id(db.last_insert_rowid())
        }
    };
    if let Some(sort) = new.sort {
        // What the user has said stays.
        let sql = "UPDATE account SET kind = ?1, sort = ?2 WHERE id = ?3 AND sort IS NULL AND coalesce(kind, ?1) = ?1";
        db.execute(sql, params![sorts::kind_of(sort)?, sort, id])?;
    }
    db.execute(
        "UPDATE account SET bank_id = ?1, bank_name = (SELECT name FROM bank WHERE id = ?1), bank_ref = ?2, iban = coalesce(?3, iban), address = ?4,
                currency = ?5, rates = ?6, synced_at = iif(?7, synced_at, ?8)
         WHERE id = ?9",
        params![bank, new.reference, new.iban, new.address, new.currency, serde_json::to_string(&foreign)?, gaps, Timestamp::now(), id],
    )?;
    show_accounts(db)?;
    intake::take(db, id, &statement, &Origin::Bank)?;
    if let Some(holdings) = holdings {
        hold(db, id, holdings)?;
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
    remember_worth(db, app.today())?;
    Ok(trouble)
}

/// Whether another bank that can still be fetched from has an account.
fn elsewhere(db: &Connection, bank: Id, account: Id) -> Result<bool> {
    let sql = format!("SELECT EXISTS (SELECT 1 FROM account a JOIN bank k ON k.id = a.bank_id WHERE a.id = ? AND k.id <> ? AND NOT {CUT})");
    Ok(db.query_row(&sql, params![account, bank], |r| r.get(0))?)
}

pub fn converted(mut statement: Statement, currency: &str, factor: f64) -> Statement {
    if factor != 1.0 {
        let convert = |cents: i64| (cents as f64 * factor).round() as i64;
        for entry in &mut statement.entries {
            entry.raw = Some(entry.amount);
            entry.currency = Some(currency.to_owned());
            entry.amount = convert(entry.amount);
        }
        statement.balance = statement.balance.map(|(day, balance)| (day, convert(balance)));
    }
    statement
}

fn priced(holdings: Vec<Holding>, factor: f64) -> Vec<Holding> {
    holdings.into_iter().map(|h| Holding { price: h.price.map(|p| p * factor), paid: h.paid.map(|p| p * factor), ..h }).collect()
}

/// Makes one position out of several lots of the same share.
fn joined(holdings: Vec<Holding>) -> Vec<Holding> {
    let mut list: Vec<Holding> = vec![];
    let mut places: HashMap<String, usize> = HashMap::new();
    for new in holdings {
        let Some(place) = places.get(&new.isin) else {
            places.insert(new.isin.clone(), list.len());
            list.push(new);
            continue;
        };
        let known = &mut list[*place];
        let pieces = known.pieces + new.pieces;
        let mean = |a: f64, b: f64| if pieces == 0.0 { a } else { (a * known.pieces + b * new.pieces) / pieces };
        let price = known.price.zip(new.price).map(|(a, b)| mean(a, b)).or(known.price).or(new.price);
        let paid = known.paid.zip(new.paid).map(|(a, b)| mean(a, b));
        (known.pieces, known.price, known.paid) = (pieces, price, paid);
    }
    list
}

fn hold(db: &Connection, account: Id, holdings: Vec<Holding>) -> Result {
    let holdings = joined(holdings);
    let before = Sorter::new(db)?;
    let kept: Vec<String> = holdings.iter().map(|h| h.isin.clone()).collect();
    let sold = "UPDATE holding SET pieces = 0 WHERE account_id = ? AND isin NOT IN (SELECT value FROM json_each(?))";
    db.execute(sold, params![account, serde_json::to_string(&kept)?])?;
    // A split changes how many pieces every earlier payout was for.
    let mut split = db.prepare(
        "UPDATE booking SET held = held * ?3 / h.pieces FROM holding h
         WHERE h.id = booking.holding_id AND h.account_id = ?1 AND h.isin = ?2 AND max(?3 / h.pieces, h.pieces / ?3) >= 2
           AND ?3 * ?4 BETWEEN h.pieces * h.price * 0.8 AND h.pieces * h.price * 1.25",
    )?;
    // The last trade is newer than what a bank says for about a day. A price
    // that is far off means a split, or a bond that is counted differently.
    let traded = "?5 IS NULL OR julianday(traded_at) > julianday(?7) - 1 AND ?5 BETWEEN price / 2 AND price * 2";
    let sql = format!(
        "INSERT INTO holding (account_id, isin, name, pieces, price, paid) VALUES (?1, ?2, ?3, ?4, coalesce(?5, 0), ?6)
         ON CONFLICT (account_id, isin) DO UPDATE SET name = excluded.name, pieces = excluded.pieces, paid = coalesce(excluded.paid, paid),
                price = iif({traded}, price, ?5), traded_at = iif({traded}, traded_at, NULL)"
    );
    let mut hold = db.prepare(&sql)?;
    let mut new = 0;
    for h in holdings {
        // Some services only know a ticker, which is part of many a word.
        new += db.execute("INSERT OR IGNORE INTO share SELECT holder, ?1 FROM account WHERE id = ?2 AND length(?1) = 12", params![h.isin, account])?;
        split.execute(params![account, h.isin, h.pieces, h.price])?;
        hold.execute(params![account, h.isin, h.name, h.pieces, h.price, h.paid, Timestamp::now()])?;
    }
    if new > 0 {
        intake::sort_trades(db, &before)?;
        bookings::follow_purchases(db)?;
    }
    shares::tie(db)?;
    // What was sold stays for as long as bookings tell of it.
    db.execute(
        "DELETE FROM holding WHERE account_id = ? AND pieces = 0 AND NOT EXISTS (SELECT 1 FROM booking WHERE holding.id IN (holding_id, trade_id))",
        [account],
    )?;
    Ok(())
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
    db.execute(
        "UPDATE account SET first_worth = w.value, first_day = ?1 FROM worth w
         WHERE w.account_id = account.id AND w.month = ?2 AND w.value > 0 AND first_day IS NULL",
        params![today, month(today)],
    )?;
    Ok(())
}

/// Ends a connection. Its accounts stay with their bookings and are kept by
/// hand from then on.
pub fn drop_bank(db: &Connection, who: &Who, name: &str) -> Result {
    if db.execute("DELETE FROM bank WHERE name = ? AND holder = ?", params![name, who.person])? == 0 { Err(Error::NotFound) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_bank_that_never_finishes_counts_as_down() {
        let late = in_time(PATIENCE, std::future::pending::<Result>()).await;
        assert_eq!(late.unwrap_err().code(), "service_down");
        assert!(in_time(PATIENCE, async { Ok(()) }).await.is_ok());
    }

    fn depot(shares: usize) -> Delivery {
        let share = |n: usize| Holding { isin: n.to_string(), name: "Fonds".into(), pieces: 1.0, price: None, paid: None };
        Delivery { accounts: vec![Delivered { holdings: Some((0..shares).map(share).collect()), ..Delivered::default() }], ..Delivery::default() }
    }

    #[test]
    fn a_bank_with_more_than_anybody_has_is_turned_down() {
        let accounts = |count: usize| Delivery { accounts: (0..count).map(|_| Delivered::default()).collect(), ..Delivery::default() };
        assert!(accounts(ACCOUNTS).within_reason().is_ok() && accounts(ACCOUNTS + 1).within_reason().is_err());
        assert!(depot(POSITIONS).within_reason().is_ok() && depot(POSITIONS + 1).within_reason().is_err());
        let named =
            |reference: usize| Delivery { accounts: vec![Delivered { reference: "x".repeat(reference), ..Delivered::default() }], ..Delivery::default() };
        assert!(named(REFERENCE).within_reason().is_ok() && named(REFERENCE + 1).within_reason().is_err());
    }

    #[test]
    fn what_is_too_long_to_read_is_shortened() {
        let entry = Entry { payee: "ü".repeat(5000), purpose: "b".repeat(5000), reference: Some("c".repeat(5000)), ..Entry::default() };
        let fine = Entry { payee: "Bäcker".into(), reference: Some("7".into()), ..Entry::default() };
        let mut new =
            Delivered { name: "ä".repeat(5000), statement: Statement { entries: vec![entry, fine.clone()], ..Statement::default() }, ..Delivered::default() };
        new.shorten();
        let [long, short] = &new.statement.entries[..] else { panic!() };
        assert_eq!((new.name.chars().count(), long.payee.chars().count(), long.purpose.len(), &long.reference), (NAME, TEXT, TEXT, &None));
        assert_eq!(*short, fine);
        assert_eq!(titled(&"a".repeat(5000), &"b".repeat(5000), true).len(), 2 * NAME + 1);
    }

    #[test]
    fn lots_of_one_share_become_one_position() {
        let lot = |isin: &str, pieces: f64| Holding { isin: isin.into(), name: isin.into(), pieces, price: Some(2.0), paid: None };
        let list = joined(vec![lot("A", 1.0), lot("B", 2.0), lot("A", 3.0)]);
        assert_eq!(list.iter().map(|h| (h.isin.as_str(), h.pieces)).collect::<Vec<_>>(), [("A", 4.0), ("B", 2.0)]);
    }

    #[test]
    fn a_list_ends_when_its_pages_do_not() {
        let mut pages = Pages::default();
        assert!(pages.turn(1000, "a").is_ok() && pages.turn(2000, "b").is_ok());
        assert!(pages.turn(3000, "a").is_err(), "a page that was there before");
        assert!(Pages::default().turn(ROWS + 1, "a").is_err());
        let mut pages = Pages::default();
        assert_eq!((0..).take_while(|n| pages.turn(1, &n.to_string()).is_ok()).count(), PAGES);
    }
}

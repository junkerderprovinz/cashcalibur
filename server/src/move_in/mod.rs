//! Brings over what somebody has collected in another finance app.

mod apps;
mod sheet;

use std::collections::{BTreeSet, HashMap, HashSet};

use axum::Json;
use axum::extract::{Extension, Multipart, Query, State};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::accounts::{self, set_balance};
use crate::app::App;
use crate::auth::Who;
use crate::commands::Answer;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::intake::{self, Entry, Statement};
use crate::places::{self, Place};
use crate::press::Press;
use crate::rates;
use crate::sorting::Sorter;
use crate::ways::converted;
use apps::{Found, Label, Read};

pub const LARGEST: usize = 50 << 20;

/// Days between the two sides of a move, when the file does not tie them.
const APART: i64 = 3;

#[derive(Deserialize)]
pub struct From {
    from: String,
    #[serde(default)]
    since: i64,
}

/// What the user has decided about a file.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Choices {
    places: Vec<PlaceChoice>,
    accounts: Vec<AccountChoice>,
    columns: Option<HashMap<String, usize>>,
}

#[derive(Deserialize)]
struct PlaceChoice {
    #[serde(default)]
    group: String,
    name: String,
    /// None leaves its bookings without a category.
    place: Option<Place>,
}

#[derive(Deserialize)]
struct AccountChoice {
    /// As the file calls it.
    name: String,
    /// An account that is here, or else a name for a new one.
    to: Option<Id>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Serialize)]
struct Look {
    count: usize,
    known: usize,
    from: Option<Date>,
    to: Option<Date>,
    accounts: Vec<LookAccount>,
    categories: Vec<LookCategory>,
}

#[derive(Serialize)]
struct LookAccount {
    name: String,
    /// The account here, None if there will be a new one.
    account: Option<Id>,
    count: usize,
}

#[derive(Serialize)]
struct LookCategory {
    group: String,
    name: String,
    count: usize,
    place: Option<Place>,
}

async fn form(mut form: Multipart) -> Result<(Choices, Vec<u8>)> {
    let broken = |_| Error::Invalid("form_unclear");
    let mut choices = Choices::default();
    while let Some(field) = form.next_field().await.map_err(broken)? {
        match field.name() {
            Some("choices") => choices = serde_json::from_slice(&field.bytes().await.map_err(broken)?).map_err(|_| Error::Invalid("form_unclear"))?,
            Some("file") => return Ok((choices, field.bytes().await.map_err(|_| Error::Invalid("file_too_large"))?.to_vec())),
            _ => {}
        }
    }
    Err(Error::Invalid("form_unclear"))
}

/// Reads the file and has the rates at hand for what is in it.
async fn open(app: &App, from: &str, file: Vec<u8>, choices: &Choices) -> Result<Read> {
    let (from, columns, today) = (from.to_owned(), choices.columns.clone(), app.today());
    let read = tokio::task::spawn_blocking(move || apps::read(&from, &file, columns.as_ref(), today)).await??;
    let Read::Found(mut found) = read else { return Ok(read) };
    found.rows.retain(|r| r.entry.amount != 0);
    if found.rows.is_empty() {
        return Err(Error::Invalid("file_empty"));
    }
    if found.rows.iter().map(|r| &r.account).collect::<HashSet<_>>().len() > accounts::TOO_MANY {
        return Err(Error::Invalid("accounts_too_many"));
    }
    let foreign = {
        let db = app.db();
        let mut currencies: BTreeSet<String> = found.rows.iter().filter_map(|r| r.currency.clone()).collect();
        if db.query_row("SELECT EXISTS (SELECT 1 FROM account)", [], |r| r.get(0))? {
            currencies.insert(rates::main(&db)?);
        }
        currencies.len() > 1
    };
    if foreign {
        rates::refresh(app).await?;
    }
    Ok(Read::Found(found))
}

/// Goes through the whole move without keeping any of it, so that what the
/// user is shown is what will happen.
pub async fn look(State(app): State<App>, Extension(who): Extension<Who>, Query(from): Query<From>, multipart: Multipart) -> Result<Json<serde_json::Value>> {
    let (choices, file) = form(multipart).await?;
    let found = match open(&app, &from.from, file, &choices).await? {
        Read::Found(found) => found,
        Read::Unclear(unclear) => return Ok(Json(json!({ "unclear": unclear }))),
    };
    let mut db = app.read(&who)?;
    let tx = db.transaction()?;
    let categories = suggest(&tx, &found, &choices)?;
    let accounts = accounts_of(&tx, &from.from, &found, &choices)?;
    let known = run(&tx, &who, &from.from, &found, &choices, app.today())?.known;
    let days = || found.rows.iter().map(|r| r.entry.day);
    Ok(Json(json!(Look { count: found.rows.len(), known, from: days().min(), to: days().max(), accounts, categories })))
}

#[derive(Serialize, Deserialize, Default)]
struct Done {
    added: usize,
    known: usize,
    accounts: Vec<Id>,
}

pub async fn take(
    State(app): State<App>,
    Extension(who): Extension<Who>,
    press: Press,
    Query(from): Query<From>,
    multipart: Multipart,
) -> Result<Json<Answer>> {
    let (choices, file) = form(multipart).await?;
    let Read::Found(found) = open(&app, &from.from, file, &choices).await? else { return Err(Error::Invalid("columns_unknown")) };
    let done = press.count(&app, &who, |db| run(db, &who, &from.from, &found, &choices, app.today()))?;
    Answer::new(&app, &who, from.since, json!(done))
}

/// The accounts of the file in the order they appear, with those here that
/// they belong to.
fn accounts_of(db: &Connection, from: &str, found: &Found, choices: &Choices) -> Result<Vec<LookAccount>> {
    let mut list: Vec<LookAccount> = vec![];
    for row in &found.rows {
        if let Some(known) = list.iter_mut().find(|a| a.name == row.account) {
            known.count += 1;
            continue;
        }
        let account = match choices.accounts.iter().find(|c| c.name == row.account) {
            Some(AccountChoice { to: Some(id), .. }) => Some(*id),
            // Asking for a new account a second time means the one from before.
            Some(_) => went_to(db, from, &row.account)?,
            None => place_of(db, from, &row.account, row.iban.as_deref())?,
        };
        list.push(LookAccount { name: row.account.clone(), account, count: 1 });
    }
    Ok(list)
}

fn went_to(db: &Connection, from: &str, name: &str) -> Result<Option<Id>> {
    let sql = "SELECT account_id FROM moved_in WHERE source = ? AND name = ? AND account_id IN temp.visible";
    Ok(db.query_row(sql, [from, name], |r| r.get(0)).optional()?)
}

/// Knows an account by where it went the last time, then by its IBAN or name.
fn place_of(db: &Connection, from: &str, name: &str, iban: Option<&str>) -> Result<Option<Id>> {
    let known = went_to(db, from, name)?;
    if known.is_some() {
        return Ok(known);
    }
    let sql = "SELECT id FROM account WHERE id IN temp.visible AND (iban = ?2 OR fold(name) = fold(?1) AND (iban IS NULL OR ?2 IS NULL))
               ORDER BY iban IS NOT ?2 LIMIT 1";
    Ok(db.query_row(sql, params![name, iban], |r| r.get(0)).optional()?)
}

fn suggest(db: &Connection, found: &Found, choices: &Choices) -> Result<Vec<LookCategory>> {
    let mut sums: Vec<(&Label, usize, i64)> = vec![];
    let mut at = HashMap::new();
    for row in found.rows.iter().filter(|r| !r.moved) {
        let Some(label) = &row.label else { continue };
        let i = *at.entry(label).or_insert_with(|| {
            sums.push((label, 0, 0));
            sums.len() - 1
        });
        sums[i].1 += 1;
        sums[i].2 += row.entry.amount;
    }
    sums.sort_by_key(|(_, count, _)| std::cmp::Reverse(*count));
    let sorter = Sorter::new(db)?;
    let mut list = vec![];
    for (label, count, sum) in sums {
        let place = match chosen(choices, label) {
            Some(place) => place.clone(),
            None => guess(db, &sorter, label, sum)?.map(|id| Place::of(db, id)).transpose()?,
        };
        list.push(LookCategory { group: label.group.clone(), name: label.name.clone(), count, place });
    }
    Ok(list)
}

fn chosen<'a>(choices: &'a Choices, label: &Label) -> Option<&'a Option<Place>> {
    choices.places.iter().find(|c| c.group == label.group && c.name == label.name).map(|c| &c.place)
}

/// The same name wins, then income for what brings money, then what the name
/// sounds like.
fn guess(db: &Connection, sorter: &Sorter, label: &Label, sum: i64) -> Result<Option<i64>> {
    let sql = "SELECT c.id FROM category c LEFT JOIN category p ON p.id = c.parent_id
               WHERE fold(c.name) = fold(?1) OR p.id IS NULL AND fold(c.name) = fold(?2)
               ORDER BY fold(c.name) = fold(?1) DESC, fold(coalesce(p.name, '')) = fold(?2) DESC, p.id IS NOT NULL LIMIT 1";
    let same = db.query_row(sql, [&label.name, &label.group], |r| r.get(0)).optional()?;
    if same.is_some() {
        return Ok(same);
    }
    if sum > 0 {
        return places::fixed(db, "in");
    }
    Ok(sorter.by_words(&label.name).or_else(|| sorter.by_words(&label.group)))
}

fn run(db: &Connection, who: &Who, from: &str, found: &Found, choices: &Choices, today: Date) -> Result<Done> {
    let places: HashMap<(String, String), Option<i64>> =
        suggest(db, found, choices)?.into_iter().map(|c| Ok(((c.group, c.name), c.place.map(|p| p.id(db)).transpose()?))).collect::<Result<_>>()?;
    let mut done = Done::default();
    let mut ours = HashMap::new();
    let mut added = vec![];
    for account in accounts_of(db, from, found, choices)? {
        let rows: Vec<_> = found.rows.iter().filter(|r| r.account == account.name).collect();
        let mut currencies = rows.iter().filter_map(|r| r.currency.as_deref());
        let currency = match currencies.next() {
            Some(first) if currencies.any(|c| c != first) => return Err(Error::Invalid("currency_mixed")),
            Some(first) => first.to_owned(),
            None => rates::main(db)?,
        };
        let iban = rows.iter().find_map(|r| r.iban.as_deref());
        let id = match account.account {
            Some(id) => {
                accounts::must_see(db, id)?;
                id
            }
            None => create(db, who, from, &account.name, iban, &currency, choices)?,
        };
        let entries = rows.iter().map(|r| Entry { reference: r.entry.reference.as_ref().map(|r| format!("{from}:{r}")), ..r.entry.clone() });
        // The bank may call the other side differently than the app does.
        let statement = Statement { entries: entries.collect(), balance: found.balances.get(&account.name).copied(), loose: true, ..Statement::default() };
        let factor = rates::factor(db, &currency)?;
        let mut statement = converted(statement, factor);
        let balance = statement.balance.take();
        let last: Option<Date> = db.query_row("SELECT max(day) FROM booking WHERE account_id = ?", [id], |r| r.get(0))?;
        let past = || -> Result<i64> {
            let sql = "SELECT coalesce(sum(amount), 0) FROM booking WHERE account_id = ? AND day <= ?";
            Ok(db.query_row(sql, params![id, last.unwrap_or(today)], |r| r.get(0))?)
        };
        let before = past()?;
        let taken = intake::take(db, id, &statement)?;
        done.added += taken.added;
        done.known += taken.known;
        match balance {
            Some((day, balance)) if account.account.is_none() || last.is_none_or(|last| day >= last) && by_hand(db, id)? => set_balance(db, id, balance, day)?,
            _ if account.account.is_none() => {
                let opening = found.openings.get(&account.name).map_or(0, |o| (*o as f64 * factor).round() as i64);
                db.execute("UPDATE account SET opening = ? WHERE id = ?", params![opening, id])?;
            }
            // What is older than anything here is already in the balance.
            _ => {
                db.execute("UPDATE account SET opening = opening - ? WHERE id = ?", params![past()? - before, id])?;
            }
        }
        db.execute("INSERT OR REPLACE INTO moved_in VALUES (?, ?, ?)", params![from, account.name, id])?;
        added.extend(taken.fresh.iter().map(|(i, booking)| (rows[*i], *booking, id)));
        ours.insert(account.name, id);
        done.accounts.push(id);
    }

    let moves = places::fixed(db, "move")?;
    let mut open = HashSet::new();
    for (row, booking, account) in &added {
        if let Some(note) = &row.note {
            db.execute("UPDATE booking SET note = coalesce(note, ?) WHERE id = ?", params![note, booking])?;
        }
        if row.moved {
            db.execute("UPDATE booking SET aside = 1, category_id = coalesce(?, category_id) WHERE id = ?", params![moves, booking])?;
            match row.other.as_ref().and_then(|o| ours.get(o)) {
                Some(other) => route(db, *booking, row.entry.amount, *account, *other)?,
                None => drop(open.insert(*booking)),
            }
        } else if let Some(label) = &row.label {
            let place = places.get(&(label.group.clone(), label.name.clone())).copied().flatten();
            db.execute("UPDATE booking SET category_id = ? WHERE id = ? AND route_from IS NULL", params![place, booking])?;
        }
    }
    tie(db, &open)?;
    Ok(done)
}

fn create(db: &Connection, who: &Who, from: &str, name: &str, iban: Option<&str>, currency: &str, choices: &Choices) -> Result<Id> {
    who.must_own()?;
    let called = choices.accounts.iter().find(|c| c.name == name).and_then(|c| c.called.as_deref());
    let title = match from {
        "finanzguru" => "Finanzguru",
        "wallet" => "Wallet",
        "ynab" => "YNAB",
        "moneymoney" => "MoneyMoney",
        "outbank" => "Outbank",
        "monarch" => "Monarch",
        "securo" => "Securo",
        "firefly" => "Firefly III",
        _ => "Konto",
    };
    rates::settle(db, currency)?;
    let id = accounts::add(db, called.unwrap_or(if name.is_empty() { title } else { name }), iban)?;
    db.execute("UPDATE account SET currency = ? WHERE id = ?", params![currency, id])?;
    Ok(id)
}

fn by_hand(db: &Connection, account: Id) -> Result<bool> {
    Ok(db.query_row("SELECT bank_id IS NULL FROM account WHERE id = ?", [account], |r| r.get(0))?)
}

fn route(db: &Connection, booking: Id, amount: i64, account: Id, other: Id) -> Result {
    let (from, to) = if amount < 0 { (account, other) } else { (other, account) };
    db.execute("UPDATE booking SET route_from = ?, route_to = ? WHERE id = ?", params![from, to, booking])?;
    Ok(())
}

/// Finds the two sides of a move that the file only marks as one.
fn tie(db: &Connection, open: &HashSet<Id>) -> Result {
    let ids = serde_json::to_string(&open.iter().map(|id| id.0).collect::<Vec<_>>())?;
    let mut read = db.prepare(
        "SELECT a.id, a.amount, a.account_id, b.id, b.account_id FROM booking a JOIN booking b ON b.amount = -a.amount AND b.account_id <> a.account_id
         WHERE a.amount < 0 AND a.id IN (SELECT value FROM json_each(?1)) AND b.id IN (SELECT value FROM json_each(?1))
           AND a.route_from IS NULL AND b.route_from IS NULL AND abs(julianday(a.day) - julianday(b.day)) <= ?2
         ORDER BY abs(julianday(a.day) - julianday(b.day)), a.id, b.id",
    )?;
    let pairs = read.query_map(params![ids, APART], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
    let mut tied = HashSet::new();
    for pair in pairs.collect::<rusqlite::Result<Vec<(Id, i64, Id, Id, Id)>>>()? {
        let (out, amount, account, back, other) = pair;
        if !tied.contains(&out) && !tied.contains(&back) {
            route(db, out, amount, account, other)?;
            route(db, back, -amount, other, account)?;
            tied.extend([out, back]);
        }
    }
    Ok(())
}

//! Brings over what somebody has collected in another finance app.

mod actual;
mod apps;
mod cashew;
mod database;
mod gnucash;
mod json;
mod ods;
mod qif;
mod sheet;
mod supa;
mod sure;
mod xls;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use axum::Json;
use axum::extract::{Extension, Multipart, Query, State};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::OwnedMutexGuard;

use crate::app::App;
use crate::auth::Who;
use crate::calendar::days_later;
use crate::commands::Answer;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::import::room::too_large;
use crate::intake::{self, Entry, Fresh, Origin, Statement};
use crate::payee::Payee;
use crate::places::{self, Place};
use crate::press::Press;
use crate::rates;
use crate::sorting::Sorter;
use crate::ways::converted;
use crate::{accounts, bookings, goals, limits, names};
use apps::{Found, Label, Read, Row};

pub const LARGEST: usize = 50 << 20;

/// Categories that somebody may have collected. Each one is looked up here.
const TOO_MANY_CATEGORIES: usize = 5000;

/// Days between the two sides of a move, when the file does not tie them.
const APART: i32 = 3;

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
    /// Lines that stay behind because nobody can read their day or mean its year.
    undated: usize,
    /// Bookings of shares, which stay behind as well.
    trades: usize,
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
            Some("file") if choices.places.len() > TOO_MANY_CATEGORIES || choices.accounts.len() > accounts::TOO_MANY => break,
            Some("file") => return Ok((choices, field.bytes().await.map_err(|_| too_large())?.to_vec())),
            _ => {}
        }
    }
    Err(Error::Invalid("form_unclear"))
}

/// Reads the file and has the rates at hand for what is in it.
async fn open(app: &App, who: &Who, from: &str, file: Vec<u8>, choices: &Choices) -> Result<(Read, OwnedMutexGuard<()>)> {
    let (from, columns, today) = (from.to_owned(), choices.columns.clone(), app.today());
    let (read, rest) = app.load.unpack(who, move || apps::read(&from, &file, columns.as_ref(), today)).await?;
    let Read::Found(mut found) = read else { return Ok((read, rest)) };
    found.rows.retain(|r| r.entry.amount != 0);
    let all = found.rows.len();
    found.rows.retain(|r| limits::day(r.entry.day).is_ok());
    found.undated += all - found.rows.len();
    found.balances.retain(|_, (day, _)| limits::day(*day).is_ok());
    for amount in found.rows.iter().map(|r| r.entry.amount).chain(found.openings.values().map(|o| o.amount)) {
        apps::payable(amount)?;
    }
    let written = found.rows.iter_mut().map(|r| &mut r.currency).chain(found.openings.values_mut().map(|o| &mut o.currency));
    for currency in written.flatten() {
        *currency = rates::code(currency).ok_or(Error::Invalid("currency_unknown"))?;
    }
    if found.rows.is_empty() && found.openings.is_empty() {
        return Err(Error::Invalid(if found.undated > 0 { "days_unclear" } else { "file_empty" }));
    }
    if found.rows.iter().map(|r| &r.account).chain(found.openings.keys()).collect::<HashSet<_>>().len() > accounts::TOO_MANY {
        return Err(Error::Invalid("accounts_too_many"));
    }
    let sorted = found.rows.iter().filter(|r| !r.moved).filter_map(|r| r.label.as_ref()).collect::<HashSet<_>>().len();
    if sorted > TOO_MANY_CATEGORIES {
        return Err(Error::Invalid("categories_too_many"));
    }
    let mut currencies: BTreeSet<String> =
        found.rows.iter().filter_map(|r| r.currency.clone()).chain(found.openings.values().filter_map(|o| o.currency.clone())).collect();
    {
        let db = app.db();
        if rates::settled(&db)? {
            currencies.insert(rates::main(&db)?);
        }
    }
    if currencies.len() > 1 {
        rates::refresh(app, &currencies.iter().map(String::as_str).collect::<Vec<_>>()).await?;
    }
    Ok((Read::Found(found), rest))
}

/// Goes through the whole move without keeping any of it, so that what the
/// user is shown is what will happen.
pub async fn look(State(app): State<App>, Extension(who): Extension<Who>, Query(from): Query<From>, multipart: Multipart) -> Result<Json<serde_json::Value>> {
    let (choices, file) = form(multipart).await?;
    let (read, _rest) = open(&app, &who, &from.from, file, &choices).await?;
    let found = match read {
        Read::Found(found) => found,
        Read::Unclear(unclear) => return Ok(Json(json!({ "unclear": unclear }))),
    };
    let mut db = app.read(&who)?;
    let tx = db.transaction()?;
    let categories = suggest(&tx, &found, &choices)?;
    let accounts = accounts_of(&tx, &from.from, &found, &choices)?;
    let known = run(&tx, &from.from, &found, &choices)?.known;
    let days = || found.rows.iter().map(|r| r.entry.day);
    Ok(Json(json!(Look {
        count: found.rows.len(),
        known,
        from: days().min(),
        to: days().max(),
        undated: found.undated,
        trades: found.trades,
        accounts,
        categories
    })))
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
    let (read, _rest) = open(&app, &who, &from.from, file, &choices).await?;
    let Read::Found(found) = read else { return Err(Error::Invalid("columns_unknown")) };
    let done = press.count(&app, &who, |db| run(db, &from.from, &found, &choices))?;
    Answer::new(&app, &who, from.since, json!(done))
}

/// The accounts of the file in the order they appear, with those here that
/// they belong to. Some only have an opening balance.
fn accounts_of(db: &Connection, from: &str, found: &Found, choices: &Choices) -> Result<Vec<LookAccount>> {
    let mut list: Vec<LookAccount> = vec![];
    let rows = found.rows.iter().map(|r| (&r.account, &r.iban, 1));
    let openings = found.openings.iter().map(|(name, opening)| (name, &opening.iban, 0));
    for (name, iban, count) in rows.chain(openings) {
        if let Some(known) = list.iter_mut().find(|a| a.name == *name) {
            known.count += count;
            continue;
        }
        let account = match choices.accounts.iter().find(|c| c.name == *name) {
            Some(AccountChoice { to: Some(id), .. }) => Some(taker(db, *id)?),
            // Without a name nothing tells that the one from before is meant.
            Some(_) if name.is_empty() => None,
            // Asking for a new account a second time means the one from before.
            Some(_) => went_to(db, from, name)?,
            None if name.is_empty() => recognised(db, from, found)?,
            None => place_of(db, from, name, iban.as_deref())?,
        };
        list.push(LookAccount { name: name.clone(), account, count });
    }
    Ok(list)
}

/// An account the user has chosen, which has to be one for money.
fn taker(db: &Connection, id: Id) -> Result<Id> {
    accounts::must_see(db, id)?;
    if accounts::kind(db, id)? == "krypto" { Err(Error::Invalid("account_unfit")) } else { Ok(id) }
}

/// The account that has most of what the file holds from the same time, for a
/// file that does not name one. Two exports of one app call a payee the same,
/// so there the names have to agree as well. Those of others are left to be
/// chosen.
fn recognised(db: &Connection, from: &str, found: &Found) -> Result<Option<Id>> {
    let mut read = db.prepare(
        "SELECT day, coalesce(raw, split_sum, amount), iif(source = ?1, payee_key, '') FROM booking
         WHERE account_id = ?2 AND NOT fix AND (split_of IS NULL OR split_of = id)",
    )?;
    let entries: Vec<_> = found.rows.iter().filter(|r| r.account.is_empty()).map(|r| (&r.entry, Payee::of(&r.entry.payee, &r.entry.purpose).key)).collect();
    let mut best = (0, None);
    for id in db.prepare("SELECT id FROM account WHERE holder = (SELECT person_id FROM temp.me) ORDER BY id")?.query_map([], |r| r.get(0))? {
        let id: Id = id?;
        let mut here: HashMap<(Date, i64, String), usize> = HashMap::new();
        for booking in read.query_map(params![from, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
            *here.entry(booking?).or_default() += 1;
        }
        let days = || here.keys().map(|k| k.0);
        let (Some(first), Some(last)) = (days().min(), days().max()) else { continue };
        let then = entries.iter().filter(|(e, _)| (first..=last).contains(&e.day));
        let all = then.clone().count();
        let mut known = 0;
        for (entry, key) in then {
            for key in [key.as_str(), ""] {
                if let Some(left) = here.get_mut(&(entry.day, entry.amount, key.to_owned()))
                    && *left > 0
                {
                    *left -= 1;
                    known += 1;
                    break;
                }
            }
        }
        if known * 2 > all && known > best.0 {
            best = (known, Some(id));
        }
    }
    Ok(best.1)
}

fn went_to(db: &Connection, from: &str, name: &str) -> Result<Option<Id>> {
    let sql = "SELECT account_id FROM moved_in WHERE source = ? AND name = ? AND account_id IN temp.visible AND person_id = (SELECT person_id FROM temp.me)";
    Ok(db.query_row(sql, [from, name], |r| r.get(0)).optional()?)
}

/// Knows an account by where it went the last time, then by its IBAN or name.
/// Both can be made up by whoever shares one, so only the user's own count.
fn place_of(db: &Connection, from: &str, name: &str, iban: Option<&str>) -> Result<Option<Id>> {
    let known = went_to(db, from, name)?;
    if known.is_some() {
        return Ok(known);
    }
    let sql = "SELECT id FROM account WHERE holder = (SELECT person_id FROM temp.me) AND (iban = ?2 OR fold(name) = fold(?1) AND (iban IS NULL OR ?2 IS NULL))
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
    let mut chosen: HashMap<(&str, &str), &Option<Place>> = HashMap::new();
    for choice in &choices.places {
        chosen.entry((&choice.group, &choice.name)).or_insert(&choice.place);
    }
    let mut list = vec![];
    for (label, count, sum) in sums {
        let place = match chosen.get(&(label.group.as_str(), label.name.as_str())) {
            Some(place) => (*place).clone(),
            None => guess(db, &sorter, label, sum)?.map(|id| Place::of(db, id)).transpose()?,
        };
        list.push(LookCategory { group: label.group.clone(), name: label.name.clone(), count, place });
    }
    Ok(list)
}

/// The same name in either language wins, then income for what brings money,
/// then what the name sounds like.
fn guess(db: &Connection, sorter: &Sorter, label: &Label, sum: i64) -> Result<Option<i64>> {
    let sql = "SELECT c.id FROM category c LEFT JOIN category p ON p.id = c.parent_id
               WHERE fold(c.name) = fold(?1) OR p.id IS NULL AND fold(c.name) = fold(?2)
               ORDER BY fold(c.name) = fold(?1) DESC, fold(coalesce(p.name, '')) = fold(?2) DESC, p.id IS NOT NULL LIMIT 1";
    let same = |name: &str, group: &str| db.query_row(sql, [name, group], |r| r.get(0)).optional();
    let found = match same(&label.name, &label.group)? {
        None => same(names::stored(&label.name), names::stored(&label.group))?,
        found => found,
    };
    if found.is_some() {
        return Ok(found);
    }
    if sum > 0 {
        return places::fixed(db, "in");
    }
    Ok(sorter.by_words(&label.name).or_else(|| sorter.by_words(&label.group)))
}

fn run(db: &Connection, from: &str, found: &Found, choices: &Choices) -> Result<Done> {
    let places: HashMap<(String, String), Option<i64>> =
        suggest(db, found, choices)?.into_iter().map(|c| Ok(((c.group, c.name), c.place.map(|p| p.id(db)).transpose()?))).collect::<Result<_>>()?;
    let mut done = Done::default();
    let mut ours = HashMap::new();
    let mut added = vec![];
    let before = goals::Before::of(db)?;
    let mut feeding = vec![];
    for account in accounts_of(db, from, found, choices)? {
        let rows: Vec<&Row> = found.rows.iter().filter(|r| r.account == account.name).collect();
        let opening = found.openings.get(&account.name);
        let mut currencies = rows.iter().filter_map(|r| r.currency.as_deref()).chain(opening.and_then(|o| o.currency.as_deref()));
        let currency = match currencies.next() {
            Some(first) if currencies.any(|c| c != first) => return Err(Error::Invalid("currency_mixed")),
            Some(first) => first.to_owned(),
            None => rates::main(db)?,
        };
        let iban = rows.iter().find_map(|r| r.iban.as_deref()).or(opening.and_then(|o| o.iban.as_deref()));
        let id = match account.account {
            Some(id) => {
                accounts::must_see(db, id)?;
                if !found.closed.contains(&account.name) {
                    accounts::bring_back(db, id)?;
                }
                id
            }
            None => {
                let id = create(db, from, &account.name, iban, &currency, choices)?;
                db.execute("UPDATE account SET archived = ? WHERE id = ?", params![found.closed.contains(&account.name), id])?;
                id
            }
        };
        let entries = rows.iter().map(|r| Entry { reference: r.entry.reference.as_ref().map(|r| format!("{from}:{r}")), ..r.entry.clone() });
        // The bank itself knows better what a connected account holds.
        let balance = if by_hand(db, id)? { found.balances.get(&account.name).copied() } else { None };
        let factor = rates::factor(db, &currency)?;
        let statement = converted(Statement { entries: entries.collect(), balance, ..Statement::default() }, &currency, factor);
        let taken = intake::enter(db, id, &statement, &Origin::App(from.to_owned()))?;
        done.added += taken.added;
        done.known += taken.known;
        feeding.extend(taken.feeding);
        if let (None, Some(opening)) = (account.account, opening) {
            db.execute("UPDATE account SET opening = ? WHERE id = ?", params![(opening.amount as f64 * factor).round() as i64, id])?;
        }
        db.execute("INSERT OR REPLACE INTO moved_in SELECT person_id, ?, ?, ? FROM temp.me", params![from, account.name, id])?;
        added.extend(taken.fresh.into_iter().map(|f| (rows[f.entry], f, id)));
        ours.insert(account.name, id);
        done.accounts.push(id);
    }
    intake::connect(db, added.iter().map(|(_, fresh, _)| fresh))?;

    let moves = places::fixed(db, "move")?;
    let mut open = HashSet::new();
    for (row, Fresh { booking, sorted, .. }, account) in &added {
        if let Some(note) = &row.note {
            db.execute("UPDATE booking SET note = coalesce(note, ?) WHERE id = ?", params![limits::cut(note, limits::LONGEST_NOTE), booking])?;
        }
        if row.moved {
            db.execute("UPDATE booking SET aside = 1, category_id = coalesce(?, category_id) WHERE id = ?", params![moves, booking])?;
            match row.other.as_ref().and_then(|o| ours.get(o)) {
                Some(other) => route(db, *booking, row.entry.amount, *account, *other)?,
                None => drop(open.insert(*booking)),
            }
        } else if let Some(label) = &row.label
            && !sorted
        {
            let place = places.get(&(label.group.clone(), label.name.clone())).copied().flatten();
            db.execute("UPDATE booking SET category_id = ? WHERE id = ? AND route_from IS NULL", params![place, booking])?;
        }
    }
    tie(db, &open)?;
    before.grow(db, &feeding)?;
    bookings::follow_purchases(db)?;
    Ok(done)
}

fn create(db: &Connection, from: &str, name: &str, iban: Option<&str>, currency: &str, choices: &Choices) -> Result<Id> {
    let called = choices.accounts.iter().find(|c| c.name == name).and_then(|c| c.called.clone());
    let title = match from {
        "finanzguru" => "Finanzguru",
        "wallet" => "Wallet",
        "ynab" => "YNAB",
        "moneymoney" => "MoneyMoney",
        "outbank" => "Outbank",
        "monarch" => "Monarch",
        "securo" => "Securo",
        "firefly" => "Firefly III",
        "finanzblick" => "finanzblick",
        "moneymanager" => "Money Manager",
        "monefy" => "Monefy",
        "actual" => "Actual Budget",
        "lexware" => "Lexware FinanzManager",
        "quicken" => "Quicken",
        "banking4" => "Banking4",
        "gnucash" => "GnuCash",
        "onemoney" => "1Money",
        "moneytracker" => "Money Tracker",
        "sure" => "Sure",
        "cashew" => "Cashew",
        "ezbookkeeping" => "ezBookkeeping",
        _ => "Konto",
    };
    rates::settle(db, [currency].into_iter())?;
    let called = match called {
        Some(called) => limits::name(&called)?.to_owned(),
        None if name.is_empty() => free_name(db, title)?,
        None => name.to_owned(),
    };
    let id = accounts::add(db, &called, iban)?;
    db.execute("UPDATE account SET currency = ? WHERE id = ?", params![currency, id])?;
    Ok(id)
}

/// The name with a number behind it where it is in use.
fn free_name(db: &Connection, name: &str) -> Result<String> {
    let mut used = db.prepare("SELECT EXISTS (SELECT 1 FROM account WHERE fold(name) = fold(?) AND id IN temp.visible)")?;
    let mut free = name.to_owned();
    let mut number = 1;
    while used.query_row([&free], |r| r.get(0))? {
        number += 1;
        free = format!("{name} {number}");
    }
    Ok(free)
}

fn by_hand(db: &Connection, account: Id) -> Result<bool> {
    Ok(db.query_row("SELECT bank_id IS NULL FROM account WHERE id = ?", [account], |r| r.get(0))?)
}

fn route(db: &Connection, booking: Id, amount: i64, account: Id, other: Id) -> Result {
    let (from, to) = if amount < 0 { (account, other) } else { (other, account) };
    // Whoever holds the account is not told of one they do not see.
    db.execute(
        "UPDATE booking SET route_from = ?1, route_to = ?2 WHERE id = ?3
         AND ?4 IN (SELECT r.account_id FROM temp.reach r JOIN account a ON a.holder = r.person_id WHERE a.id = booking.account_id)",
        params![from, to, booking, other],
    )?;
    Ok(())
}

/// Finds the two sides of a move that the file only marks as one. The nearest
/// days go first.
fn tie(db: &Connection, open: &HashSet<Id>) -> Result {
    type Side = (Id, Date, i64, Id);
    let ids = serde_json::to_string(&open.iter().map(|id| id.0).collect::<Vec<_>>())?;
    let mut read =
        db.prepare("SELECT id, day, amount, account_id FROM booking WHERE id IN (SELECT value FROM json_each(?)) AND route_from IS NULL ORDER BY id")?;
    let sides = read.query_map([ids], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<Vec<Side>>>()?;
    let (mut gone, came): (Vec<Side>, Vec<Side>) = sides.into_iter().partition(|(_, _, amount, _)| *amount < 0);
    let mut waiting: HashMap<(Date, i64), BTreeMap<Id, VecDeque<Id>>> = HashMap::new();
    for (id, day, amount, account) in came {
        waiting.entry((day, amount)).or_default().entry(account).or_default().push_back(id);
    }
    for apart in 0..=APART {
        let mut left = vec![];
        for (out, day, amount, account) in gone {
            let days = [days_later(day, -apart), days_later(day, apart)];
            let there = days.into_iter().filter_map(|day| Some((day, waiting.get(&(day, -amount))?)));
            let others = there.flat_map(|(day, accounts)| accounts.iter().map(move |(other, list)| (list.front(), *other, day)));
            let first = others.filter(|(back, other, _)| back.is_some() && *other != account).min();
            let Some((_, other, on)) = first else {
                left.push((out, day, amount, account));
                continue;
            };
            let list = waiting.get_mut(&(on, -amount)).and_then(|accounts| accounts.get_mut(&other));
            if let Some(back) = list.and_then(VecDeque::pop_front) {
                route(db, out, amount, account, other)?;
                route(db, back, -amount, other, account)?;
            }
        }
        gone = left;
    }
    Ok(())
}

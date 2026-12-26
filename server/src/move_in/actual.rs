//! The database of Actual Budget, out of the archive it exports. Its CSV file
//! does not say which bookings are transfers.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};

use jiff::civil::Date;
use rusqlite::config::DbConfig;
use rusqlite::{Connection, OptionalExtension, Row as Record};
use zip::ZipArchive;

use super::apps::{Found, Label, Row, first_named, payable};
use super::sheet::must_fit;
use crate::error::{Error, Result};
use crate::intake::Entry;

const MOST_ROWS: usize = 200_000;

const TABLES: [&str; 7] = ["accounts", "payees", "payee_mapping", "categories", "category_groups", "category_mapping", "transactions"];

pub fn read(bytes: &[u8]) -> Result<Found> {
    let db = open(&unpacked(bytes)?).map_err(|_| Error::Invalid("file_unknown"))?;
    let budget = Budget::of(&db).map_err(|_| Error::Invalid("file_unknown"))?;
    if budget.bookings.len() > MOST_ROWS { Err(Error::Invalid("file_too_large")) } else { budget.found() }
}

fn unpacked(bytes: &[u8]) -> Result<Vec<u8>> {
    let unknown = || Error::Invalid("file_unknown");
    must_fit(bytes)?;
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| unknown())?;
    let name = zip.file_names().filter_map(|n| n.ok()).find(|n| n.rsplit('/').next() == Some("db.sqlite")).ok_or_else(unknown)?.into_owned();
    let mut database = vec![];
    zip.by_name(&name).map_err(|_| unknown())?.read_to_end(&mut database).map_err(|_| unknown())?;
    if database.starts_with(b"SQLite format 3\0") { Ok(database) } else { Err(unknown()) }
}

/// Opens a database that anybody may have made up. Only tables with nothing to
/// run in them are read.
fn open(bytes: &[u8]) -> anyhow::Result<Connection> {
    let mut db = Connection::open_in_memory()?;
    for (config, on) in [
        (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
        (DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false),
    ] {
        db.set_db_config(config, on)?;
    }
    db.deserialize_read_exact("main", bytes, bytes.len(), true)?;
    // A constraint may hold an expression that takes forever.
    db.pragma_update(None, "ignore_check_constraints", true)?;
    for table in TABLES {
        anyhow::ensure!(is_plain(&db, table)?, "{table} is no plain table");
        let state: String = db.query_row(&format!("PRAGMA quick_check({table})"), [], |r| r.get(0))?;
        anyhow::ensure!(state == "ok", "{table} is damaged");
    }
    Ok(db)
}

fn is_plain(db: &Connection, table: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM pragma_table_list WHERE schema = 'main' AND name = ?1 AND type = 'table')
                  AND NOT EXISTS (SELECT 1 FROM pragma_table_xinfo(?1) WHERE hidden)";
    db.query_row(sql, [table], |r| r.get(0))
}

#[derive(Clone)]
struct Payee {
    name: String,
    /// The account on the other side, where the payee stands for a transfer.
    account: Option<String>,
}

struct Booking {
    id: String,
    whole: bool,
    part_of: Option<String>,
    account: String,
    category: Option<String>,
    payee: Option<String>,
    imported: String,
    note: Option<String>,
    amount: i64,
    date: i64,
    opening: bool,
}

struct Budget {
    currency: Option<String>,
    accounts: HashMap<String, String>,
    closed: HashSet<String>,
    payees: HashMap<String, Payee>,
    labels: HashMap<String, Label>,
    bookings: Vec<Booking>,
}

impl Budget {
    fn of(db: &Connection) -> rusqlite::Result<Budget> {
        let mut budget =
            Budget { currency: None, accounts: HashMap::new(), closed: HashSet::new(), payees: HashMap::new(), labels: HashMap::new(), bookings: vec![] };
        if is_plain(db, "preferences")? {
            let sql = "SELECT substr(value, 1, 200) FROM preferences WHERE id = 'defaultCurrencyCode' AND value <> ''";
            budget.currency = db.query_row(sql, [], |r| r.get(0)).optional()?;
        }

        let sql = "SELECT id, substr(ifnull(name, ''), 1, 200), ifnull(closed, 0) FROM accounts WHERE ifnull(tombstone, 0) = 0 ORDER BY closed, rowid";
        let mut taken = HashSet::new();
        for (id, name, closed) in all(db, sql, |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))? {
            let mut free = name.clone();
            let mut number = 1;
            while !taken.insert(free.clone()) {
                number += 1;
                free = format!("{name} {number}");
            }
            if closed {
                budget.closed.insert(free.clone());
            }
            budget.accounts.insert(id, free);
        }

        let sql = "SELECT id, substr(ifnull(name, ''), 1, 200), transfer_acct FROM payees WHERE ifnull(tombstone, 0) = 0";
        budget.payees = all(db, sql, |r| Ok((r.get(0)?, Payee { name: r.get(1)?, account: r.get(2)? })))?.into_iter().collect();
        merged(db, "SELECT id, targetId FROM payee_mapping WHERE targetId <> id", &mut budget.payees)?;

        let groups: HashMap<String, String> =
            all(db, "SELECT id, substr(ifnull(name, ''), 1, 200) FROM category_groups", |r| Ok((r.get(0)?, r.get(1)?)))?.into_iter().collect();
        let sql = "SELECT id, substr(name, 1, 200), cat_group FROM categories WHERE ifnull(tombstone, 0) = 0 AND name <> ''";
        budget.labels = all(db, sql, |r| {
            let group = r.get::<_, Option<String>>(2)?.and_then(|id| groups.get(&id).cloned()).unwrap_or_default();
            Ok((r.get(0)?, Label { group, name: r.get(1)? }))
        })?
        .into_iter()
        .collect();
        merged(db, "SELECT id, transferId FROM category_mapping WHERE transferId <> id", &mut budget.labels)?;

        let sql = format!(
            "SELECT id, ifnull(isParent, 0), iif(ifnull(isChild, 0), ifnull(parent_id, ''), NULL), acct, category, description, ifnull(imported_description, ''),
                    notes, CAST(round(ifnull(amount, 0)) AS INTEGER), CAST(date AS INTEGER), ifnull(starting_balance_flag, 0)
             FROM transactions WHERE ifnull(tombstone, 0) = 0 AND acct IS NOT NULL AND date IS NOT NULL ORDER BY date, rowid LIMIT {}",
            MOST_ROWS + 1
        );
        budget.bookings = all(db, &sql, |r| {
            Ok(Booking {
                id: r.get(0)?,
                whole: r.get(1)?,
                part_of: r.get(2)?,
                account: r.get(3)?,
                category: r.get(4)?,
                payee: r.get(5)?,
                imported: r.get(6)?,
                note: r.get(7)?,
                amount: r.get(8)?,
                date: r.get(9)?,
                opening: r.get(10)?,
            })
        })?;
        Ok(budget)
    }

    fn found(&self) -> Result<Found> {
        let mut found = Found { closed: self.closed.clone(), ..Found::default() };
        // What the parts of a divided booking leave open.
        let mut left: HashMap<&str, i64> = HashMap::new();
        let mut wholes: HashMap<&str, &Booking> = HashMap::new();
        for booking in &self.bookings {
            payable(booking.amount)?;
            if booking.whole {
                left.insert(&booking.id, booking.amount);
                wholes.insert(&booking.id, booking);
            }
        }
        for booking in &self.bookings {
            if let Some(left) = booking.part_of.as_deref().and_then(|id| left.get_mut(id)) {
                *left -= booking.amount;
            }
        }
        for booking in &self.bookings {
            let whole = match &booking.part_of {
                Some(id) => match wholes.get(id.as_str()) {
                    Some(whole) => Some(*whole),
                    None => continue,
                },
                None => None,
            };
            let Some(account) = self.accounts.get(&booking.account) else { continue };
            let amount = if booking.whole { left[booking.id.as_str()] } else { booking.amount };
            if booking.opening {
                let opening = found.openings.entry(account.clone()).or_default();
                opening.amount += amount;
                opening.currency.clone_from(&self.currency);
                continue;
            }
            let Some(day) = day(booking.date) else {
                found.undated += usize::from(amount != 0);
                continue;
            };
            let payee = booking.payee.as_ref().or(whole.and_then(|w| w.payee.as_ref())).and_then(|id| self.payees.get(id));
            let other = payee.and_then(|p| p.account.as_ref()).and_then(|id| self.accounts.get(id));
            let label = booking.category.as_ref().filter(|_| !booking.whole).and_then(|id| self.labels.get(id));
            let imported = if booking.imported.is_empty() { whole.map_or("", |w| &w.imported) } else { &booking.imported };
            let note = booking.note.as_deref().unwrap_or_default();
            let named = [other.map_or("", String::as_str), payee.map_or("", |p| &p.name), imported, note];
            let name = first_named(named.into_iter().chain(label.map(|l| l.name.as_str())));
            found.rows.push(Row {
                account: account.clone(),
                currency: self.currency.clone(),
                entry: Entry {
                    day,
                    payee: name.to_owned(),
                    purpose: if imported == name { String::new() } else { imported.to_owned() },
                    amount,
                    reference: Some(booking.id.clone()),
                    ..Entry::default()
                },
                label: label.cloned(),
                note: Some(note).filter(|n| *n != name && !n.is_empty()).map(str::to_owned),
                moved: payee.is_some_and(|p| p.account.is_some()),
                other: other.cloned(),
                ..Row::default()
            });
        }
        Ok(found)
    }
}

fn all<T>(db: &Connection, sql: &str, read: impl FnMut(&Record) -> rusqlite::Result<T>) -> rusqlite::Result<Vec<T>> {
    db.prepare(sql)?.query_map([], read)?.collect()
}

/// Lets what was merged into another go by the other's name.
fn merged<T: Clone>(db: &Connection, sql: &str, known: &mut HashMap<String, T>) -> rusqlite::Result<()> {
    for (id, target) in all(db, sql, |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        match known.get(&target).cloned() {
            Some(target) => known.insert(id, target),
            None => known.remove(&id),
        };
    }
    Ok(())
}

/// A day as the number 20261224.
fn day(number: i64) -> Option<Date> {
    Date::new((number / 10_000).try_into().ok()?, (number / 100 % 100).try_into().ok()?, (number % 100).try_into().ok()?).ok()
}

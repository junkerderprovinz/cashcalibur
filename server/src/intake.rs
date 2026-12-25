//! Takes over what a bank or a statement file delivers.

use std::collections::HashMap;
use std::collections::hash_map::Entry as MapEntry;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::accounts::{set_balance, tie_payouts};
use crate::error::Result;
use crate::ids::Id;
use crate::payee::Payee;
use crate::sorting::Sorter;
use crate::{contracts, goals, places, projects};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Entry {
    pub day: Date,
    pub payee: String,
    pub purpose: String,
    pub iban: Option<String>,
    pub amount: i64,
    /// The amount in the currency of the account, where that is not the main one.
    pub raw: Option<i64>,
    /// What `raw` is counted in.
    pub currency: Option<String>,
    pub reference: Option<String>,
    /// Nobody is named on the other side, and `payee` is the bank's own text.
    pub nameless: bool,
}

#[derive(Debug, Default)]
pub struct Statement {
    pub iban: Option<String>,
    pub entries: Vec<Entry>,
    /// The balance at the end of a day.
    pub balance: Option<(Date, i64)>,
    /// The payees may be called differently here, so that day and amount have
    /// to do.
    pub loose: bool,
}

#[derive(Serialize, Default)]
pub struct Taken {
    pub added: usize,
    pub known: usize,
    /// Which entry became which booking.
    #[serde(skip)]
    pub fresh: Vec<(usize, Id)>,
}

/// Adds what is new. Two statements may overlap and a file may repeat what the
/// bank has sent. A reference tells bookings apart, but not every format has
/// one and not every bank keeps it, so what looks alike is also counted against
/// each other per day.
pub fn take(db: &Connection, account: Id, statement: &Statement) -> Result<Taken> {
    let sorter = Sorter::new(db)?;
    let mut taken = Taken::default();
    let mut left = HashMap::new();
    let mut referenced = db.prepare("SELECT EXISTS (SELECT 1 FROM booking WHERE account_id = ? AND bank_ref = ?)")?;
    let mut others = vec![];
    for (i, entry) in statement.entries.iter().enumerate() {
        let payee = Payee::of(&entry.payee, &entry.purpose);
        // Every format puts the bank's own text together in its own way, so no
        // key of a payee stands for it.
        let key = (!statement.loose).then(|| if entry.nameless { String::new() } else { payee.key.clone() });
        if entry.reference.is_some() && referenced.query_row(params![account, entry.reference], |r| r.get(0))? {
            *alike(db, &mut left, account, entry, key)? -= 1;
            taken.known += 1;
        } else {
            others.push((i, entry, payee, key));
        }
    }
    for (i, entry, payee, key) in others {
        let left = alike(db, &mut left, account, entry, key)?;
        *left -= 1;
        if *left >= 0 {
            taken.known += 1;
            continue;
        }
        let category = sorter.place(&payee.name, entry.amount);
        let id = match written_down(db, account, entry)? {
            Some(id) => {
                db.execute(
                    "UPDATE booking SET own = 0, day = ?1, name = ?2, payee_key = ?3, purpose = ?4, iban = ?5, bank_ref = ?6, category_id = coalesce(category_id, ?7),
                            raw = ?8, currency = ?9, nameless = ?10
                     WHERE id = ?11 OR split_of = ?11",
                    params![
                        entry.day,
                        payee.name,
                        payee.key,
                        entry.purpose,
                        entry.iban,
                        entry.reference,
                        category,
                        entry.raw,
                        entry.currency,
                        entry.nameless,
                        id
                    ],
                )?;
                // The bank may call the other side of a contract differently.
                db.execute("UPDATE contract SET payee_key = ? WHERE id = (SELECT contract_id FROM booking WHERE id = ?)", params![payee.key, id])?;
                id
            }
            None => {
                db.execute(
                    "INSERT INTO booking (account_id, day, name, payee_key, purpose, iban, amount, raw, currency, nameless, category_id, bank_ref)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    params![
                        account,
                        entry.day,
                        payee.name,
                        payee.key,
                        entry.purpose,
                        entry.iban,
                        entry.amount,
                        entry.raw,
                        entry.currency,
                        entry.nameless,
                        category,
                        entry.reference
                    ],
                )?;
                Id(db.last_insert_rowid())
            }
        };
        taken.fresh.push((i, id));
        taken.added += 1;
    }
    tie_transfers(db)?;
    contracts::link(db)?;
    tie_payouts(db)?;
    for (_, id) in &taken.fresh {
        let sql = "UPDATE booking SET category_id = c.category_id FROM contract c
                   WHERE booking.id = ? AND c.id = booking.contract_id AND c.category_id IS NOT NULL";
        db.execute(sql, [id])?;
        projects::gather(db, *id)?;
        goals::feed(db, *id)?;
    }
    if let Some((day, balance)) = statement.balance {
        set_balance(db, account, balance, day)?;
    }
    Ok(taken)
}

/// Gives the bookings a category that came before there was one.
pub fn sort(db: &Connection) -> Result {
    let sorter = Sorter::new(db)?;
    let mut read = db.prepare("SELECT id, name, amount FROM booking WHERE category_id IS NULL AND route_from IS NULL AND NOT fix")?;
    let loose = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<(i64, String, i64)>>>()?;
    for (id, name, amount) in loose {
        db.execute("UPDATE booking SET category_id = ? WHERE id = ?", params![sorter.place(&name, amount), id])?;
    }
    db.execute("UPDATE booking SET category_id = ? WHERE category_id IS NULL AND route_from IS NOT NULL", [places::fixed(db, "move")?])?;
    Ok(())
}

type Left = HashMap<(Date, i64, Option<String>), i64>;

/// How many bookings like this one are there that no entry was matched with.
fn alike<'a>(db: &Connection, left: &'a mut Left, account: Id, entry: &Entry, key: Option<String>) -> Result<&'a mut i64> {
    let amount = entry.raw.unwrap_or(entry.amount);
    Ok(match left.entry((entry.day, amount, key)) {
        MapEntry::Occupied(o) => o.into_mut(),
        // One that was divided still counts with its whole sum.
        MapEntry::Vacant(v) => {
            let sql =
                "SELECT count(*) FROM booking WHERE account_id = ?1 AND day = ?2 AND coalesce(raw, split_sum, amount) = ?3 AND (?4 IS NULL OR ?4 = '' AND nameless OR payee_key = ?4)
                       AND NOT own AND (split_of IS NULL OR split_of = id)";
            let count = db.query_row(sql, params![account, entry.day, amount, v.key().2], |r| r.get(0))?;
            v.insert(count)
        }
    })
}

/// Money between two accounts known here is no spending. The second account
/// may have come later, so this looks at the older bookings as well.
fn tie_transfers(db: &Connection) -> Result {
    db.execute(
        "UPDATE booking SET aside = 1, category_id = coalesce(?, category_id),
                route_from = iif(amount < 0, account_id, o.id), route_to = iif(amount < 0, o.id, account_id)
         FROM account o WHERE o.iban = booking.iban AND o.id <> booking.account_id AND booking.route_from IS NULL",
        [places::fixed(db, "move")?],
    )?;
    Ok(())
}

/// A booking the user entered by hand a few days before the bank had it.
fn written_down(db: &Connection, account: Id, entry: &Entry) -> Result<Option<Id>> {
    let sql = "SELECT id FROM booking
               WHERE account_id = ?1 AND own AND NOT fix AND coalesce(split_sum, amount) = ?2 AND (split_of IS NULL OR split_of = id)
                 AND abs(julianday(day) - julianday(?3)) <= 4
               ORDER BY abs(julianday(day) - julianday(?3)) LIMIT 1";
    Ok(db.query_row(sql, params![account, entry.amount, entry.day], |r| r.get(0)).optional()?)
}

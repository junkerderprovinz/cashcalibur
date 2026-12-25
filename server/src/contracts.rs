use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::calendar::month;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::payee::Payee;
use crate::places::{self, Place};
use crate::recurring::{self, Candidate};

/// `amount` is what one debit takes, `every` how many months lie between two,
/// `from` the month of the first.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contract {
    /// None for one that is only offered.
    #[serde(skip_serializing_if = "Option::is_none", skip_deserializing)]
    pub id: Option<Id>,
    pub name: String,
    pub amount: i64,
    #[serde(skip_serializing_if = "Option::is_none", skip_deserializing)]
    pub before: Option<Before>,
    pub day: i8,
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    pub from: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    #[serde(default = "monthly")]
    pub every: i32,
    #[serde(default)]
    pub reserve: bool,
    /// How to get out of it, empty while nobody has said so.
    #[serde(default)]
    pub notice: String,
    #[serde(default)]
    pub remind: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remind_in: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remind_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub papers: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none", skip_deserializing)]
    pub account: Option<Id>,
}

fn monthly() -> i32 {
    1
}

#[derive(Serialize)]
pub struct Before {
    pub amount: i64,
    pub until: String,
}

pub fn list(db: &Connection) -> Result<Vec<Contract>> {
    let mut read = db.prepare(
        "SELECT id, name, amount, day, category_id, since, until, every, reserve, notice, remind, remind_in, remind_from, papers
         FROM temp.seen_contract ORDER BY amount / every DESC",
    )?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        let place = r.get::<_, Option<i64>>(4)?.map(|c| Place::of(db, c)).transpose()?;
        let (category, sub) = place.map_or((None, None), |p| (Some(p.category), p.sub));
        let papers: Option<String> = r.get(13)?;
        list.push(Contract {
            id: Some(Id(id)),
            name: r.get(1)?,
            amount: r.get(2)?,
            before: before(db, id)?,
            day: r.get(3)?,
            category,
            sub,
            from: r.get(5)?,
            until: r.get(6)?,
            every: r.get(7)?,
            reserve: r.get(8)?,
            notice: r.get(9)?,
            remind: r.get(10)?,
            remind_in: r.get(11)?,
            remind_from: r.get(12)?,
            papers: papers.map(|p| serde_json::from_str(&p)).transpose()?,
            account: recurring::last_booking(db, id)?.map(|l| l.1),
        });
    }
    Ok(list)
}

/// The price before the current one and the last month it was paid in.
fn before(db: &Connection, id: i64) -> Result<Option<Before>> {
    let sql = "WITH paid AS (SELECT id, day, coalesce(split_sum, amount) AS amount FROM temp.seen_booking WHERE contract_id = ?1)
               SELECT -amount, substr(day, 1, 7) FROM paid WHERE amount <> (SELECT amount FROM paid ORDER BY day DESC, id DESC LIMIT 1) ORDER BY day DESC LIMIT 1";
    Ok(db.query_row(sql, [id], |r| Ok(Before { amount: r.get(0)?, until: r.get(1)? })).optional()?)
}

pub fn find(db: &Connection, name: &str) -> Result<i64> {
    let sql = "SELECT id FROM temp.seen_contract WHERE fold(name) = fold(?)";
    db.query_row(sql, [name.trim()], |r| r.get(0)).optional()?.ok_or(Error::NotFound)
}

pub fn put(db: &Connection, was: Option<&str>, new: Contract) -> Result {
    let old = was.map(|was| find(db, was)).transpose()?;
    if new.name.trim().is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    free(db, &new.name, old)?;
    let category = places::optional(db, new.category, new.sub)?;
    let id = match old {
        Some(id) => id,
        None => add(db, &new.name, &Payee::of(&new.name, "").key)?,
    };
    db.execute(
        "UPDATE contract SET name = ?, amount = ?, day = ?, every = ?, since = ?, until = ?, category_id = ?, reserve = ?, notice = ?, remind = ?,
                remind_in = ?, remind_from = ?, papers = ? WHERE id = ?",
        params![
            new.name.trim(),
            new.amount.abs(),
            new.day.clamp(1, 31),
            new.every.clamp(1, 24),
            new.from,
            new.until,
            category,
            new.reserve,
            new.notice,
            new.remind,
            new.remind_in,
            new.remind_from,
            new.papers.map(|p| p.to_string()),
            id
        ],
    )?;
    if old.is_none() { link(db) } else { Ok(()) }
}

pub fn free(db: &Connection, name: &str, but: Option<i64>) -> Result {
    let taken = "SELECT EXISTS (SELECT 1 FROM contract WHERE fold(name) = fold(?) AND id IS NOT ?)";
    if db.query_row(taken, params![name.trim(), but], |r| r.get(0))? { Err(Error::Invalid("name_taken")) } else { Ok(()) }
}

/// A contract with nothing but its name, for the caller to fill in.
pub fn add(db: &Connection, name: &str, payee_key: &str) -> Result<i64> {
    db.execute(
        "INSERT INTO contract (name, payee_key, amount, day, since, made_by) VALUES (?, ?, 0, 1, '', (SELECT person_id FROM temp.me))",
        params![name.trim(), payee_key],
    )?;
    let id = db.last_insert_rowid();
    db.execute("DELETE FROM no_contract WHERE payee_key = ?", [payee_key])?;
    Ok(id)
}

pub fn remove(db: &Connection, name: &str) -> Result {
    let id = find(db, name)?;
    db.execute("INSERT OR IGNORE INTO no_contract SELECT payee_key FROM contract WHERE id = ?", [id])?;
    db.execute("DELETE FROM contract WHERE id = ?", [id])?;
    Ok(())
}

fn candidate(db: &Connection, name: &str, today: Date) -> Result<Candidate> {
    recurring::candidates(db, today)?.into_iter().find(|c| c.name == name).ok_or(Error::NotFound)
}

pub fn take(db: &Connection, name: &str, today: Date) -> Result {
    let found = candidate(db, name, today)?;
    free(db, &found.name, None)?;
    let id = add(db, &found.name, &found.key)?;
    db.execute(
        "UPDATE contract SET amount = ?, day = ?, every = ?, since = ?, category_id = ? WHERE id = ?",
        params![found.amount, found.day, found.every, month(found.since), found.category, id],
    )?;
    link(db)
}

pub fn decline(db: &Connection, name: &str, today: Date) -> Result {
    db.execute("INSERT OR IGNORE INTO no_contract VALUES (?)", [candidate(db, name, today)?.key])?;
    Ok(())
}

/// Ties bookings to the contract of their payee, leaving out those whose
/// amount is too far off, and takes over the latest price. A divided booking
/// counts with its whole sum and stands on its first part. Somebody invited only
/// ties what they see, or a guess would tell them about the rest.
pub fn link(db: &Connection) -> Result {
    let mut tie = db.prepare(
        "UPDATE booking SET contract_id = c.id FROM contract c
         WHERE booking.contract_id IS NULL AND booking.payee_key = c.payee_key AND booking.route_from IS NULL
           AND booking.account_id IN temp.visible AND (booking.split_of IS NULL OR booking.split_of = booking.id)
           AND (c.until IS NULL OR substr(booking.day, 1, 7) <= c.until)
           AND abs(coalesce(booking.split_sum, booking.amount) + c.amount) * 100 <= c.amount * 40
         RETURNING contract_id",
    )?;
    let mut tied = tie.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
    tied.sort_unstable();
    tied.dedup();
    for id in tied {
        db.execute(
            "UPDATE contract SET amount = -b.amount
             FROM (SELECT coalesce(split_sum, amount) AS amount, account_id FROM booking WHERE contract_id = ?1 ORDER BY day DESC, id DESC LIMIT 1) b
             WHERE id = ?1 AND b.account_id IN temp.visible",
            [id],
        )?;
    }
    Ok(())
}

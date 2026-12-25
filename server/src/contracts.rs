use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::calendar::{days_between, first_due, is_missed, month, months_between, next_due};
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
    /// The regular day of the next debit, which has passed while it is late.
    /// None after the last one.
    #[serde(skip_serializing_if = "Option::is_none", skip_deserializing)]
    pub next: Option<Date>,
    /// What has been put aside for the next debit.
    #[serde(skip_serializing_if = "Option::is_none", skip_deserializing)]
    pub saved: Option<i64>,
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

pub fn list(db: &Connection, today: Date) -> Result<Vec<Contract>> {
    let mut read = db.prepare(
        "SELECT id, name, price, day, category_id, since, until, every, saving_from, notice, remind, remind_in, remind_from, papers
         FROM temp.seen_contract ORDER BY price / every DESC",
    )?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        let place = r.get::<_, Option<i64>>(4)?.map(|c| Place::of(db, c)).transpose()?;
        let (category, sub) = place.map_or((None, None), |p| (Some(p.category), p.sub));
        let papers: Option<String> = r.get(13)?;
        let (amount, day, every, from, until): (i64, i8, i32, String, Option<String>) = (r.get(2)?, r.get(3)?, r.get(7)?, r.get(5)?, r.get(6)?);
        let reserve: Option<Date> = r.get(8)?;
        let last = last_debit(db, id)?;
        let due = match &last {
            Some(last) => next_due(last.day, day, every, today),
            // Without a booking the rhythm counts from the first month.
            None => first_due(format!("{from}-01").parse().unwrap_or(today), day, every, today),
        };
        // An archived account may still get a last debit, but none after that.
        let over = last.as_ref().is_some_and(|l| l.archived && is_missed(l.day, day, every, today));
        let next = (!over && until.as_ref().is_none_or(|end| month(due) <= *end)).then_some(due);
        list.push(Contract {
            id: Some(Id(id)),
            name: r.get(1)?,
            amount,
            before: change(db, id, every)?.map(|c| c.before),
            day,
            category,
            sub,
            from,
            until,
            every,
            reserve: reserve.is_some(),
            next,
            saved: reserve.zip(next).filter(|_| every > 1).map(|(since, next)| {
                let months = (every - months_between(today, next)).min(months_between(since, today) + 1);
                amount * i64::from(months.clamp(1, every)) / i64::from(every)
            }),
            notice: r.get(9)?,
            remind: r.get(10)?,
            remind_in: r.get(11)?,
            remind_from: r.get(12)?,
            papers: papers.map(|p| serde_json::from_str(&p)).transpose()?,
            account: last.map(|l| l.account),
        });
    }
    Ok(list)
}

struct Last {
    day: Date,
    account: Id,
    archived: bool,
}

fn last_debit(db: &Connection, id: i64) -> Result<Option<Last>> {
    let sql = "SELECT b.day, b.account_id, a.archived FROM temp.seen_booking b JOIN account a ON a.id = b.account_id
               WHERE b.contract_id = ? ORDER BY b.day DESC, b.id DESC LIMIT 1";
    Ok(db.query_row(sql, [id], |r| Ok(Last { day: r.get(0)?, account: r.get(1)?, archived: r.get(2)? })).optional()?)
}

/// How the price of a contract became the current one.
pub struct Change {
    /// The first booking at the current price.
    pub id: Id,
    pub day: Date,
    pub amount: i64,
    pub before: Before,
}

struct Paid {
    id: Id,
    day: Date,
    amount: i64,
    /// What the bank took, whatever the rate was and however it was divided.
    price: (i64, Option<String>),
}

/// The last change of the price. Two prices that are paid side by side belong
/// to two debits of one provider and are none.
pub fn change(db: &Connection, contract: i64, every: i32) -> Result<Option<Change>> {
    let mut read = db.prepare(
        "SELECT id, day, -coalesce(split_sum, amount), coalesce(raw, split_sum, amount), currency FROM temp.seen_booking
         WHERE contract_id = ? ORDER BY day DESC, id DESC",
    )?;
    let paid = read
        .query_map([contract], |r| Ok(Paid { id: r.get(0)?, day: r.get(1)?, amount: r.get(2)?, price: (r.get(3)?, r.get(4)?) }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let Some(now) = paid.first() else { return Ok(None) };
    let around = |here: &Paid, other: &Paid| paid.iter().any(|p| p.price == other.price && days_between(p.day, here.day).abs() < every * 15);
    let Some(last) = paid.iter().position(|p| p.price != now.price && !around(now, p) && !around(p, now)) else { return Ok(None) };
    let before = Before { amount: paid[last].amount, until: month(paid[last].day) };
    Ok(paid[..last].iter().rfind(|p| p.price == now.price).map(|first| Change { id: first.id, day: first.day, amount: now.amount, before }))
}

pub fn find(db: &Connection, name: &str) -> Result<i64> {
    let sql = "SELECT id FROM temp.seen_contract WHERE fold(name) = fold(?)";
    db.query_row(sql, [name.trim()], |r| r.get(0)).optional()?.ok_or(Error::NotFound)
}

pub fn put(db: &Connection, was: Option<&str>, new: Contract, today: Date) -> Result {
    let old = was.map(|was| find(db, was)).transpose()?;
    if new.name.trim().is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    free(db, &new.name, old)?;
    let category = places::optional(db, new.category, new.sub)?;
    let amount = new.amount.abs();
    let id = match old {
        Some(id) => id,
        None => add(db, &new.name, &Payee::of(&new.name, "").key)?,
    };
    // Every change sends the price along that was shown, which is an older one
    // while the latest is hidden from this person.
    db.execute(
        "UPDATE contract SET name = ?1, amount = iif(?2 = (SELECT price FROM temp.seen_contract WHERE id = ?14), amount, ?2), day = ?3, every = ?4,
                since = ?5, until = ?6, category_id = ?7, saving_from = iif(?8, coalesce(saving_from, ?15), NULL), notice = ?9, remind = ?10,
                remind_in = ?11, remind_from = ?12, papers = ?13 WHERE id = ?14",
        params![
            new.name.trim(),
            amount,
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
            id,
            today
        ],
    )?;
    if old.is_none() {
        link(db)?;
        // The price that was typed is newer than any booking from before.
        db.execute("UPDATE contract SET amount = ? WHERE id = ?", params![amount, id])?;
    }
    Ok(())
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
/// counts with its whole sum and stands on its first part. Somebody invited
/// only ties what they see, and nothing they do not see is tied to a contract
/// of theirs, or a guess would tell them about the rest. A move between own
/// accounts belongs to a contract that was paid from there before.
pub fn link(db: &Connection) -> Result {
    let mut tie = db.prepare(
        "UPDATE booking SET contract_id = c.id FROM contract c
         WHERE booking.contract_id IS NULL AND booking.payee_key = c.payee_key
           AND (booking.route_from IS NULL OR EXISTS (SELECT 1 FROM booking b WHERE b.contract_id = c.id AND b.account_id = booking.account_id))
           AND (booking.split_of IS NULL OR booking.split_of = booking.id)
           AND booking.account_id IN temp.visible
           AND NOT EXISTS (SELECT 1 FROM person p WHERE p.id = c.made_by AND NOT p.owner
                           AND booking.account_id NOT IN (SELECT account_id FROM sees WHERE person_id = p.id))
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

/// Takes back a price that came from a payment which was entered wrongly.
pub fn put_right(db: &Connection, contract: Option<i64>, wrong: i64) -> Result {
    db.execute(
        "UPDATE contract SET amount = -b.amount
         FROM (SELECT coalesce(split_sum, amount) AS amount FROM booking WHERE contract_id = ?1 ORDER BY day DESC, id DESC LIMIT 1) b
         WHERE id = ?1 AND contract.amount = -?2",
        params![contract, wrong],
    )?;
    Ok(())
}

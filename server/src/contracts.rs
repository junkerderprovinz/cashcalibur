use std::collections::{BTreeSet, HashMap, HashSet};

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bookings::NAMER;
use crate::calendar::{days_between, first_due, is_missed, month, month_due, months_between, next_due};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::limits;
use crate::payee::Payee;
use crate::people;
use crate::places::{self, Place};
use crate::pot::{self, Portion};
use crate::recurring::{self, Candidate};
use crate::strays::Strays;

/// How many contracts one person can have, and how many of them for one payee.
const MOST: i64 = 1000;
const MOST_ALIKE: i64 = 50;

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
    /// The day it began, which can be long before the first debit seen here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<Date>,
    /// How many months it runs at least, counted from `start`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub term: Option<i32>,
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
    /// Who bears how much of every debit, for whoever has it shared alone.
    #[serde(skip_serializing_if = "Option::is_none", skip_deserializing)]
    pub with: Option<Vec<Portion>>,
    /// Only somebody else may change it.
    #[serde(skip_serializing_if = "is_false", skip_deserializing)]
    pub theirs: bool,
    /// Debits that may belong to it, for whoever made it to say so.
    #[serde(skip_serializing_if = "Vec::is_empty", skip_deserializing)]
    pub fitting: Vec<Id>,
}

pub fn is_false(flag: &bool) -> bool {
    !flag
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
    let mut read = db.prepare(&format!(
        "SELECT id, shown, price, day, category_id, since, until, every, saving_from, notice, remind, remind_in, remind_from, papers, start, term, {}
         FROM temp.seen_contract t ORDER BY price / every DESC",
        people::makers_alone("contract")
    ))?;
    let strays = Strays::of(db, today)?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        let place = r.get::<_, Option<i64>>(4)?.map(|c| Place::of(db, c)).transpose()?;
        let (category, sub) = place.map_or((None, None), |p| (Some(p.category), p.sub));
        let papers: Option<String> = r.get(13)?;
        let (amount, day, every, from, until): (i64, i8, i32, String, Option<String>) = (r.get(2)?, r.get(3)?, r.get(7)?, r.get(5)?, r.get(6)?);
        let from = if limits::month(&from).is_ok() { from } else { month(today) };
        let until = until.filter(|end| limits::end(end).is_ok());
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
            start: r.get(14)?,
            term: r.get(15)?,
            notice: r.get(9)?,
            remind: r.get(10)?,
            remind_in: r.get(11)?,
            remind_from: r.get(12)?,
            papers: papers.map(|p| serde_json::from_str(&p)).transpose()?,
            account: last.map(|l| l.account),
            with: pot::of_contract(db, id, amount)?,
            theirs: r.get(16)?,
            fitting: strays.fitting(db, id)?,
        });
    }
    Ok(list)
}

pub struct Last {
    pub day: Date,
    pub account: Id,
    archived: bool,
}

pub fn last_debit(db: &Connection, id: i64) -> Result<Option<Last>> {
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
    let mut days: HashMap<_, Vec<Date>> = HashMap::new();
    for p in &paid {
        days.entry(&p.price).or_default().push(p.day);
    }
    let around = |here: &Paid, other: &Paid| {
        let days = &days[&other.price];
        let later = days.partition_point(|day| *day > here.day);
        days[later.saturating_sub(1)..].iter().take(2).any(|day| days_between(*day, here.day).abs() < every * 15)
    };
    let Some(last) = paid.iter().position(|p| p.price != now.price && !around(now, p) && !around(p, now)) else { return Ok(None) };
    let before = Before { amount: paid[last].amount, until: month(paid[last].day) };
    Ok(paid[..last].iter().rfind(|p| p.price == now.price).map(|first| Change { id: first.id, day: first.day, amount: now.amount, before }))
}

pub fn find(db: &Connection, name: &str) -> Result<i64> {
    let sql = "SELECT id FROM temp.seen_contract WHERE fold(shown) = fold(?)";
    db.query_row(sql, [name.trim()], |r| r.get(0)).optional()?.ok_or(Error::NotFound)
}

pub fn put(db: &Connection, was: Option<&str>, new: Contract, today: Date) -> Result {
    let old = was.map(|was| find(db, was)).transpose()?;
    // One that came from the bank can be longer than a typed one.
    if was != Some(new.name.as_str()) {
        limits::name(&new.name)?;
    }
    limits::month(&new.from)?;
    new.until.as_deref().map_or(Ok(()), limits::end)?;
    new.start.map(limits::day).transpose()?;
    free(db, &new.name, old)?;
    let category = places::optional(db, new.category, new.sub)?;
    let amount = new.amount.abs();
    let id = match old {
        Some(id) => {
            must_be_open(db, id)?;
            let same = "SELECT (price, until, category_id) IS (?, ?, ?) FROM temp.seen_contract WHERE id = ?";
            if !db.query_row(same, params![amount, new.until, category, id], |r| r.get(0))? {
                pot::must_not_be_split(db, id)?;
            }
            rename(db, id, &new.name)?;
            id
        }
        None => add(db, &new.name, &Payee::of(&new.name, "").key)?,
    };
    set_price(db, id, amount)?;
    db.execute(
        "UPDATE contract SET day = ?, every = ?, since = ?, until = ?, category_id = ?, saving_from = iif(?, coalesce(saving_from, ?), NULL),
                notice = ?, remind = ?, remind_in = ?, remind_from = ?, papers = ?, start = ?, term = ? WHERE id = ?",
        params![
            new.day.clamp(1, 31),
            new.every.clamp(1, 60),
            new.from,
            new.until,
            category,
            new.reserve,
            today,
            new.notice,
            new.remind,
            new.remind_in,
            new.remind_from,
            new.papers.map(|p| p.to_string()),
            new.start,
            new.term.map(|t| t.clamp(1, 120)),
            id
        ],
    )?;
    if old.is_none() {
        link(db)?;
        // The price that was typed is newer than any booking from before.
        db.execute("UPDATE contract SET amount = ? WHERE id = ?", params![amount, id])?;
    }
    Ok(())
}

/// Takes over a price that was typed. Every change sends the one along that was
/// shown, which is older while the latest is hidden from this person.
pub fn set_price(db: &Connection, id: i64, amount: i64) -> Result {
    db.execute(
        "UPDATE contract SET amount = ?1, typed = ?1, typed_after = (SELECT coalesce(max(id), 0) FROM booking)
         WHERE id = ?2 AND ?1 IS NOT (SELECT price FROM temp.seen_contract WHERE id = ?2)",
        params![amount, id],
    )?;
    Ok(())
}

/// Leaves the price to the payment a contract was made with, so that both can
/// be put right in one go.
pub fn made_with(db: &Connection, id: i64, payment: i64) -> Result {
    db.execute("UPDATE contract SET typed = NULL, typed_after = NULL WHERE id = ? AND typed = -?", [id, payment])?;
    Ok(())
}

pub fn free(db: &Connection, name: &str, but: Option<i64>) -> Result {
    let taken = "SELECT EXISTS (SELECT 1 FROM temp.seen_contract WHERE fold(shown) = fold(?) AND id IS NOT ?)";
    if db.query_row(taken, params![name.trim(), but], |r| r.get(0))? { Err(Error::Invalid("name_taken")) } else { Ok(()) }
}

/// A contract with nothing but its name, for the caller to fill in. The debits
/// there are that others have entered only belong to it if none is this
/// person's own.
pub fn add(db: &Connection, name: &str, payee_key: &str) -> Result<i64> {
    let sql = "SELECT count(*) >= ? OR coalesce(sum(payee_key = ?), 0) >= ? FROM contract WHERE made_by = (SELECT person_id FROM temp.me)";
    if db.query_row(sql, params![MOST, payee_key, MOST_ALIKE], |r| r.get(0))? {
        return Err(Error::Invalid("too_many"));
    }
    db.execute(
        &format!(
            "INSERT INTO contract (name, payee_key, amount, day, since, made_by, chosen_at) SELECT '', ?1, 0, 1, '', person_id,
                 iif(EXISTS (SELECT 1 FROM temp.seen_booking b WHERE b.payee_key = ?1 AND {NAMER} = person_id), 0, (SELECT rev FROM clock))
             FROM temp.me"
        ),
        [payee_key],
    )?;
    let id = db.last_insert_rowid();
    rename(db, id, name)?;
    db.execute("DELETE FROM no_contract WHERE payee_key = ? AND person_id = (SELECT person_id FROM temp.me)", [payee_key])?;
    Ok(id)
}

/// Names a contract. Where one that this person does not see has the name, only
/// they call it so and the others see a number behind it, since a refusal would
/// tell them of the hidden one.
pub fn rename(db: &Connection, id: i64, name: &str) -> Result {
    let name = name.trim();
    if db.query_row("SELECT EXISTS (SELECT 1 FROM temp.seen_contract WHERE id = ? AND shown = ?)", params![id, name], |r| r.get(0))? {
        return Ok(());
    }
    // A number that only the app has given makes way for a name somebody typed.
    let numbered = "SELECT id, alias FROM contract WHERE fold(name) = fold(?) AND id <> ? AND alias IS NOT NULL";
    if let Some((other, alias)) = db.query_row(numbered, params![name, id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).optional()? {
        db.execute("UPDATE contract SET name = ? WHERE id = ?", params![unused(db, &alias, None)?, other])?;
    }
    db.execute("UPDATE contract SET name = ?1, alias = nullif(?2, ?1) WHERE id = ?3", params![unused(db, name, Some(id))?, name, id])?;
    Ok(())
}

/// The name itself, or with the first number behind it that is free.
fn unused(db: &Connection, name: &str, but: Option<i64>) -> Result<String> {
    let mut taken = db.prepare("SELECT EXISTS (SELECT 1 FROM contract WHERE fold(name) = fold(?) AND id IS NOT ?)")?;
    let mut free = name.to_owned();
    let mut number = 1;
    while taken.query_row(params![free, but], |r| r.get(0))? {
        number += 1;
        free = format!("{name} {number}");
    }
    Ok(free)
}

pub fn remove(db: &Connection, name: &str) -> Result {
    let id = find(db, name)?;
    // Nobody who saw it is offered it again.
    db.execute(
        "INSERT OR IGNORE INTO no_contract SELECT p.id, c.payee_key FROM contract c JOIN person p
             ON p.id = c.made_by OR p.id IN (SELECT r.person_id FROM temp.reach r JOIN booking b ON b.account_id = r.account_id WHERE b.contract_id = c.id)
         WHERE c.id = ?",
        [id],
    )?;
    delete(db, id)
}

pub fn delete(db: &Connection, id: i64) -> Result {
    may_go(db, id)?;
    db.execute("DELETE FROM contract WHERE id = ?", [id])?;
    Ok(())
}

/// Whether this person may delete a contract they see.
pub fn may_go(db: &Connection, id: i64) -> Result {
    pot::must_not_be_split(db, id)?;
    must_be_open(db, id)
}

/// Whether this person may change a contract they see.
pub fn is_open(db: &Connection, id: i64) -> Result<bool> {
    Ok(db.query_row(&format!("SELECT NOT {} FROM contract t WHERE id = ?", people::makers_alone("contract")), [id], |r| r.get(0))?)
}

pub fn must_be_open(db: &Connection, id: i64) -> Result {
    if is_open(db, id)? { Ok(()) } else { Err(Error::Invalid("contract_hidden")) }
}

fn candidate(db: &Connection, name: &str, today: Date) -> Result<Candidate> {
    recurring::candidates(db, today)?.into_iter().find(|c| c.name == name).ok_or(Error::NotFound)
}

pub fn take(db: &Connection, name: &str, today: Date) -> Result {
    let found = candidate(db, name, today)?;
    free(db, &found.name, None)?;
    let id = add(db, &found.name, &found.key)?;
    db.execute(
        "UPDATE contract SET amount = ?, day = ?, every = ?, since = ?, category_id = ?, chosen_at = (SELECT rev FROM clock) WHERE id = ?",
        params![found.amount, found.day, found.every, month(found.since), found.category, id],
    )?;
    link(db)
}

pub fn decline(db: &Connection, name: &str, today: Date) -> Result {
    db.execute("INSERT OR IGNORE INTO no_contract SELECT person_id, ? FROM temp.me", [candidate(db, name, today)?.key])?;
    Ok(())
}

/// Whether what a booking `b` took is near enough to the price of a contract `c`.
const FITS: &str = "abs(coalesce(b.split_sum, b.amount) + c.amount) * 100 <= c.amount * 40";

/// The same for a booking of this amount.
pub fn fits(amount: i64, price: i64) -> bool {
    (amount + price).abs() * 100 <= price * 40
}

/// What the latest payment took, or what somebody has typed since.
const PRICE: &str = "coalesce((SELECT -coalesce(b.split_sum, b.amount) FROM booking b
         WHERE b.contract_id = contract.id AND (typed_after IS NULL OR b.id > typed_after) ORDER BY b.day DESC, b.id DESC LIMIT 1), typed, amount)";

/// A contract that debits of its payee can belong to.
struct Open {
    id: i64,
    amount: i64,
    day: i8,
    until: Option<String>,
    maker: Option<Id>,
    chosen_at: i64,
}

/// A booking that belongs to no contract so far.
struct Loose {
    id: Id,
    day: Date,
    amount: i64,
    account: Id,
    moved: bool,
    namer: Id,
    named_at: i64,
}

/// Ties bookings to the contract of their payee, leaving out those whose
/// amount is too far off, and takes over the latest price. A divided booking
/// counts with its whole sum and stands on its first part. Everybody only ties
/// what they see, and nothing they do not see is tied to a contract of theirs,
/// or a guess would tell them about the rest. What somebody else has entered is
/// only tied where the contract was paid from that account before, or was made
/// for it, since everybody who sees the booking sees its contract from then on.
/// A move between own accounts belongs to a contract that was paid from there
/// before. Of several contracts the one paid from the same account goes first,
/// and one that was only paid from others last.
pub fn link(db: &Connection) -> Result {
    let mut read = db.prepare("SELECT payee_key, id, amount, day, until, made_by, chosen_at FROM contract")?;
    let mut rows = read.query([])?;
    let mut contracts: HashMap<String, Vec<Open>> = HashMap::new();
    while let Some(r) = rows.next()? {
        let open = Open { id: r.get(1)?, amount: r.get(2)?, day: r.get(3)?, until: r.get(4)?, maker: r.get(5)?, chosen_at: r.get(6)? };
        contracts.entry(r.get(0)?).or_default().push(open);
    }
    let mut read = db.prepare("SELECT person_id, account_id FROM temp.reach")?;
    let reach = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<HashSet<(Id, Id)>>>()?;
    let mut read = db.prepare("SELECT DISTINCT contract_id, account_id FROM booking WHERE contract_id IS NOT NULL")?;
    let paid = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<HashSet<(i64, Id)>>>()?;
    let known: HashSet<i64> = paid.iter().map(|(contract, _)| *contract).collect();

    let mut read = db.prepare(&format!(
        "SELECT b.payee_key, b.id, b.day, coalesce(b.split_sum, b.amount), b.account_id, b.route_from IS NOT NULL, {NAMER}, b.named_at FROM temp.seen_booking b
         WHERE b.contract_id IS NULL AND (b.split_of IS NULL OR b.split_of = b.id) AND b.payee_key IN (SELECT payee_key FROM contract)"
    ))?;
    let mut rows = read.query([])?;
    let mut found = vec![];
    let mut spread = false;
    while let Some(r) = rows.next()? {
        let Some(open) = contracts.get(r.get_ref(0)?.as_str()?) else { continue };
        let b = Loose { id: r.get(1)?, day: r.get(2)?, amount: r.get(3)?, account: r.get(4)?, moved: r.get(5)?, namer: r.get(6)?, named_at: r.get(7)? };
        let pays = |c: &Open| paid.contains(&(c.id, b.account));
        let takes = |c: &&Open| {
            fits(b.amount, c.amount)
                && c.maker.is_some_and(|maker| reach.contains(&(maker, b.account)) && (maker == b.namer || b.named_at <= c.chosen_at || pays(c)))
                && (!b.moved || pays(c))
                && c.until.as_ref().is_none_or(|until| month_due(b.day, c.day) <= *until)
        };
        let rank = |c: &&Open| (if pays(c) { 0 } else { 1 + i32::from(known.contains(&c.id)) }, (b.amount + c.amount).abs(), c.id);
        if let Some(contract) = open.iter().filter(takes).min_by_key(rank) {
            found.push((b.id, contract.id));
            spread |= !pays(contract);
        }
    }
    let mut tie = db.prepare("UPDATE booking SET contract_id = ? WHERE id = ?")?;
    let mut tied = BTreeSet::new();
    for (booking, contract) in found {
        tie.execute(params![contract, booking])?;
        tied.insert(contract);
    }
    for id in tied {
        db.execute(
            "UPDATE contract SET amount = -b.amount
             FROM (SELECT coalesce(split_sum, amount) AS amount, account_id FROM booking WHERE contract_id = ?1 ORDER BY day DESC, id DESC LIMIT 1) b
             WHERE id = ?1 AND b.account_id IN temp.visible",
            [id],
        )?;
    }
    // From an account that a contract has just come to, older debits belong to it too.
    if spread { link(db) } else { Ok(()) }
}

/// Whether a contract goes by the new name of a payment that `namer` had entered.
/// Only whoever made it decides what it looks for, or others could have it look
/// for whatever they guess. The bank of this person may also rename what the
/// maker has entered on their account.
pub fn may_follow(db: &Connection, payment: Id, namer: Id) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM booking b JOIN contract c ON c.id = b.contract_id JOIN account a ON a.id = b.account_id, temp.me
                              WHERE b.id = ? AND (c.made_by = me.person_id OR c.made_by = ? AND a.holder = me.person_id))";
    Ok(db.query_row(sql, [payment, namer], |r| r.get(0))?)
}

/// Takes back a price that came from a payment which was entered wrongly, and
/// returns whether it did. Without any payment left the price stands by itself.
pub fn put_right(db: &Connection, contract: Option<i64>, wrong: i64) -> Result<bool> {
    let sql = format!(
        "UPDATE contract SET amount = {PRICE}, typed = coalesce(typed, iif(EXISTS (SELECT 1 FROM booking WHERE contract_id = contract.id), NULL, amount))
         WHERE id = ? AND amount = -?"
    );
    Ok(db.execute(&sql, params![contract, wrong])? > 0)
}

/// Looks again at the contract of a payment that has become another one. With
/// the payee it had it can stay, even if the bank calls the contract differently.
/// A contract that knows its price from this payment alone goes along with it.
pub fn reconsider(db: &Connection, payment: Id, was: i64, same_payee: bool) -> Result {
    let contract = db.query_row("SELECT contract_id FROM booking WHERE id = ?", [payment], |r| r.get(0))?;
    db.execute("UPDATE booking SET contract_id = NULL WHERE id = ?", [payment])?;
    let along = "UPDATE booking SET contract_id = c.id FROM contract c
                 WHERE booking.id = ? AND c.id = ? AND c.typed IS NULL AND c.made_by = (SELECT person_id FROM temp.me)
                       AND NOT EXISTS (SELECT 1 FROM booking WHERE contract_id = c.id)";
    if db.execute(along, params![payment, contract])? > 0 {
        db.execute("UPDATE contract SET payee_key = b.payee_key FROM booking b WHERE b.id = ? AND contract.id = b.contract_id", [payment])?;
        return settle_price(db, contract);
    }
    let priced = put_right(db, contract, was)?;
    if same_payee {
        let stay = format!("UPDATE booking AS b SET contract_id = c.id FROM contract c WHERE b.id = ? AND c.id = ? AND {FITS}");
        db.execute(&stay, params![payment, contract])?;
        if priced {
            settle_price(db, contract)?;
        }
    }
    Ok(())
}

/// Makes one contract out of two for the same debits. The first goes on, unless
/// only the other one pays a loan, and takes over what it did not know itself.
pub fn unite(db: &Connection, first: i64, second: i64) -> Result {
    let of_loan = |id: i64| db.query_row("SELECT EXISTS (SELECT 1 FROM loan WHERE contract_id = ?)", [id], |r| r.get(0));
    let (stays, goes) = match (of_loan(first)?, of_loan(second)?) {
        (true, true) => return Ok(()),
        (false, true) => (second, first),
        _ => (first, second),
    };
    db.execute(
        "UPDATE contract SET since = min(contract.since, o.since), until = coalesce(contract.until, o.until),
                category_id = coalesce(contract.category_id, o.category_id), saving_from = coalesce(contract.saving_from, o.saving_from),
                notice = coalesce(nullif(contract.notice, ''), o.notice), papers = coalesce(contract.papers, o.papers),
                remind = max(contract.remind, o.remind), remind_in = coalesce(contract.remind_in, o.remind_in),
                remind_from = coalesce(contract.remind_from, o.remind_from),
                start = iif(contract.term IS NULL AND o.term IS NOT NULL, o.start, coalesce(contract.start, o.start)),
                term = coalesce(contract.term, o.term)
         FROM contract o WHERE contract.id = ? AND o.id = ?",
        [stays, goes],
    )?;
    db.execute("UPDATE booking SET contract_id = ? WHERE contract_id = ?", [stays, goes])?;
    pot::united(db, stays, goes)?;
    db.execute("DELETE FROM contract WHERE id = ?", [goes])?;
    settle_price(db, Some(stays))
}

pub fn settle_price(db: &Connection, contract: Option<i64>) -> Result {
    db.execute(&format!("UPDATE contract SET amount = {PRICE} WHERE id = ?"), [contract])?;
    Ok(())
}

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::app::show_accounts;
use crate::auth::Who;
use crate::calendar::{month, months_later};
use crate::error::{Error, Result};
use crate::ids::{Id, given};
use crate::intake::{self, Origin, Statement};
use crate::people;

/// More accounts than one file can sensibly hold.
pub const TOO_MANY: usize = 200;

#[derive(Serialize)]
pub struct Account {
    id: Id,
    name: String,
    bank: Option<String>,
    /// Whether the bank still brings it. The name stays when it does not.
    connected: bool,
    balance: i64,
    /// What one unit of the other currencies in it was worth at the last fetch.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    rates: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    coins: Vec<(String, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    art: Option<String>,
    archived: bool,
}

pub fn list(db: &Connection) -> Result<Vec<Account>> {
    let mut coins = db.prepare("SELECT sign, amount FROM coin WHERE account_id = ? ORDER BY sign")?;
    let mut read = db.prepare(
        "SELECT a.id, a.name, a.bank_name, a.opening + coalesce(sum(b.amount), 0), a.kind, a.address, a.art, a.archived, a.bank_id IS NOT NULL, a.rates
         FROM account a LEFT JOIN booking b ON b.account_id = a.id
         WHERE a.id IN temp.visible GROUP BY a.id ORDER BY a.id",
    )?;
    let list = read.query_map([], |r| {
        let id: Id = r.get(0)?;
        let coins = coins.query_map([id], |c| Ok((c.get(0)?, c.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(Account {
            id,
            name: r.get(1)?,
            bank: r.get(2)?,
            balance: r.get(3)?,
            kind: r.get(4)?,
            coins,
            address: r.get(5)?,
            art: r.get(6)?,
            archived: r.get(7)?,
            connected: r.get(8)?,
            rates: r.get::<_, Option<String>>(9)?.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default(),
        })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

#[derive(Deserialize)]
pub struct New {
    name: String,
    #[serde(default)]
    balance: i64,
    bank: Option<String>,
    kind: Option<String>,
    art: Option<String>,
}

pub fn create(db: &Connection, who: &Who, new: New, today: Date) -> Result<Id> {
    who.must_own()?;
    let id = add(db, &new.name, None)?;
    let typed = (new.balance != 0).then_some(today);
    db.execute(
        "UPDATE account SET opening = ?, typed_day = ?, bank_name = ?, kind = ?, art = ? WHERE id = ?",
        params![new.balance, typed, new.bank, new.kind, new.art, id],
    )?;
    Ok(id)
}

pub fn add(db: &Connection, name: &str, iban: Option<&str>) -> Result<Id> {
    if name.trim().is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    db.execute("INSERT INTO account (name, iban) VALUES (?, ?)", params![name.trim(), iban])?;
    let id = Id(db.last_insert_rowid());
    show_accounts(db)?;
    Ok(id)
}

#[derive(Deserialize)]
pub struct Change {
    id: Id,
    name: Option<String>,
    #[serde(default, deserialize_with = "given")]
    kind: Option<Option<String>>,
    #[serde(default, deserialize_with = "given")]
    art: Option<Option<String>>,
    archived: Option<bool>,
    opening: Option<i64>,
}

pub fn change(db: &Connection, who: &Who, new: Change) -> Result {
    who.must_own()?;
    must_see(db, new.id)?;
    if let Some(name) = new.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        db.execute("UPDATE account SET name = ? WHERE id = ?", params![name, new.id])?;
    }
    if let Some(kind) = new.kind {
        db.execute("UPDATE account SET kind = ? WHERE id = ?", params![kind, new.id])?;
    }
    if let Some(art) = new.art {
        db.execute("UPDATE account SET art = ? WHERE id = ?", params![art, new.id])?;
    }
    if let Some(archived) = new.archived {
        db.execute("UPDATE account SET archived = ? WHERE id = ?", params![archived, new.id])?;
    }
    if let Some(opening) = new.opening {
        db.execute("UPDATE account SET opening = ? WHERE id = ?", params![opening, new.id])?;
    }
    Ok(())
}

pub fn remove(db: &Connection, who: &Who, id: Id) -> Result {
    who.must_own()?;
    let bank: Option<Id> = db.query_row("SELECT bank_id FROM account WHERE id = ?", [id], |r| r.get(0))?;
    if let Some(bank) = bank {
        // Another login at the same bank can bring it as well.
        db.execute(
            "INSERT OR IGNORE INTO no_account SELECT k.id, a.bank_ref FROM account a JOIN bank own ON own.id = a.bank_id JOIN bank k ON k.way = own.way
             WHERE a.id = ? AND a.bank_ref IS NOT NULL
               AND NOT EXISTS (SELECT 1 FROM account WHERE bank_id = k.id AND bank_ref = a.bank_ref AND id <> a.id)",
            [id],
        )?;
        db.execute("DELETE FROM bank WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM account WHERE bank_id = ?1 AND id <> ?2)", [bank, id])?;
    }
    db.execute("DELETE FROM account WHERE id = ?", [id])?;
    show_accounts(db)
}

/// Takes an account out of the archive, since what goes into it there would not
/// be seen anywhere.
pub fn bring_back(db: &Connection, id: Id) -> Result {
    db.execute("UPDATE account SET archived = 0 WHERE id = ?", [id])?;
    Ok(())
}

/// Lets the account of a bank go on as the one the user has kept by hand for it.
/// What both have becomes one booking and keeps what the user said about it.
pub fn join(db: &Connection, who: &Who, id: Id, by_hand: Id) -> Result {
    who.must_own()?;
    let sql = "SELECT a.opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id), 0) FROM account a, account b
               WHERE a.id = ? AND a.bank_id IS NOT NULL AND b.id = ? AND b.bank_id IS NULL";
    let balance: i64 = db.query_row(sql, [id, by_hand], |r| r.get(0))?;
    let mut read = db.prepare("SELECT id FROM booking WHERE account_id = ? AND (split_of IS NULL OR split_of = id) ORDER BY day, id")?;
    let of_bank = read.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<Id>>>()?;
    for booking in of_bank {
        // What was entered by hand can be a few days early.
        let sql = "SELECT h.id FROM booking h JOIN booking b ON b.id = ?1
                   WHERE h.account_id = ?2 AND NOT h.fix AND (h.split_of IS NULL OR h.split_of = h.id)
                     AND coalesce(h.split_sum, h.amount) = coalesce(b.split_sum, b.amount)
                     AND abs(julianday(h.day) - julianday(b.day)) <= iif(h.own, 4, 0)
                   ORDER BY abs(julianday(h.day) - julianday(b.day)), h.id LIMIT 1";
        let Some(known) = db.query_row(sql, [booking, by_hand], |r| r.get::<_, Id>(0)).optional()? else { continue };
        // Moving it to the account of the bank keeps it from being found twice.
        db.execute(
            "UPDATE booking SET (account_id, day, name, payee_key, purpose, iban, raw, currency, nameless, bank_ref)
                 = (SELECT account_id, day, name, payee_key, purpose, iban, raw, currency, nameless, bank_ref FROM booking b WHERE b.id = ?1),
                    category_id = coalesce(category_id, (SELECT category_id FROM booking b WHERE b.id = ?1)), own = 0, source = NULL
             WHERE id = ?2 OR split_of = ?2",
            [booking, known],
        )?;
        let sql = "UPDATE contract SET payee_key = b.payee_key FROM booking b WHERE b.id = ? AND contract.id = b.contract_id";
        db.execute(sql, [known])?;
        db.execute("DELETE FROM booking WHERE id = ?1 OR split_of = ?1", [booking])?;
    }
    for table in ["booking", "goal", "holding", "coin", "worth"] {
        db.execute(&format!("UPDATE OR REPLACE {table} SET account_id = ? WHERE account_id = ?"), [by_hand, id])?;
    }
    people::start_over(db, id, by_hand)?;
    db.execute("UPDATE booking SET route_from = iif(route_from = ?1, ?2, route_from), route_to = iif(route_to = ?1, ?2, route_to)", [id, by_hand])?;
    db.execute(
        "UPDATE account SET (bank_id, bank_name, bank_ref, iban, kind, address, currency, rates, synced_at)
             = (SELECT bank_id, bank_name, bank_ref, coalesce(iban, account.iban), coalesce(account.kind, kind), address, currency, rates, synced_at FROM account b WHERE b.id = ?1)
         WHERE id = ?2",
        [id, by_hand],
    )?;
    db.execute("DELETE FROM account WHERE id = ?", [id])?;
    show_accounts(db)?;
    // Its transfers and contracts are tied anew.
    intake::take(db, by_hand, &Statement::default(), &Origin::Bank)?;
    let sql = "UPDATE account SET opening = ?1 - coalesce((SELECT sum(amount) FROM booking WHERE account_id = ?2), 0) WHERE id = ?2";
    db.execute(sql, params![balance, by_hand])?;
    Ok(())
}

pub fn must_see(db: &Connection, id: Id) -> Result {
    let seen = db.query_row("SELECT EXISTS (SELECT 1 FROM temp.visible WHERE account_id = ?)", [id], |r| r.get(0))?;
    if seen { Ok(()) } else { Err(Error::NotFound) }
}

/// Brings an account in line with what is really there and leaves a booking
/// that says by how much it was off.
pub fn correct(db: &Connection, id: Id, balance: i64, today: Date) -> Result {
    must_see(db, id)?;
    let sql = "SELECT ?1 - opening - coalesce((SELECT sum(amount) FROM booking WHERE account_id = ?2), 0) FROM account WHERE id = ?2";
    let off: i64 = db.query_row(sql, params![balance, id], |r| r.get(0))?;
    if off != 0 {
        let sql = "INSERT INTO booking (account_id, day, name, payee_key, amount, own, fix, aside) VALUES (?, ?, '', '', ?, 1, 1, 1)";
        db.execute(sql, params![id, today, off])?;
    }
    db.execute("UPDATE account SET stated_day = ? WHERE id = ?", params![today, id])?;
    Ok(())
}

/// Moves the opening so that the account holds `balance` at the end of `day`.
pub fn set_balance(db: &Connection, id: Id, balance: i64, day: Date) -> Result {
    db.execute(
        "UPDATE account SET opening = ?1 - coalesce((SELECT sum(amount) FROM booking WHERE account_id = ?2 AND day <= ?3), 0), stated_day = ?3 WHERE id = ?2",
        params![balance, id, day],
    )?;
    db.execute("UPDATE booking SET settled = 1 WHERE account_id = ? AND day <= ? AND own AND NOT settled", params![id, day])?;
    Ok(())
}

#[derive(Serialize)]
pub struct Worth {
    month: String,
    value: i64,
}

/// What a booking is worth by the rates of the last fetch. The balance goes by
/// them too, so the two still fit together after the rates have moved.
const VALUED: &str = "coalesce(b.raw * (a.rates ->> b.currency) * iif(b.split_of IS NULL, 1, 1.0 * b.amount / b.split_sum), b.amount)";

/// Everything together at the end of each of the last eleven months, without
/// the archived accounts.
pub fn worth(db: &Connection, today: Date) -> Result<Vec<Worth>> {
    const USED: &str = "(SELECT id FROM account WHERE id IN temp.visible AND NOT archived)";
    let first: Option<Date> = db.query_row(&format!("SELECT min(day) FROM temp.seen_booking WHERE account_id IN {USED}"), [], |r| r.get(0))?;
    let now: i64 = db.query_row(
        &format!(
            "SELECT coalesce((SELECT sum(opening) FROM account WHERE id IN {USED}), 0)
                  + coalesce((SELECT sum(amount) FROM temp.seen_booking WHERE account_id IN {USED}), 0)"
        ),
        [],
        |r| r.get(0),
    )?;
    let mut sum = db.prepare(
        // Before its first known month a depot counts as it was then, so that
        // connecting one does not look like getting rich.
        &format!(
            "SELECT coalesce(-(SELECT CAST(round(sum({VALUED})) AS INTEGER) FROM temp.seen_booking b JOIN account a ON a.id = b.account_id
                               WHERE b.day > ?1 AND b.account_id IN {USED}), 0)
                  + coalesce((SELECT sum(coalesce(
                        (SELECT value FROM worth WHERE account_id = v.id AND month <= ?2 ORDER BY month DESC LIMIT 1),
                        (SELECT value FROM worth WHERE account_id = v.id ORDER BY month LIMIT 1))) FROM {USED} v), 0)"
        ),
    )?;
    let this = today.first_of_month();
    let mut at = months_later(this, -11).max(first.unwrap_or(this).first_of_month());
    let mut list = vec![];
    while at < this {
        let moved: i64 = sum.query_row(params![at.last_of_month(), month(at)], |r| r.get(0))?;
        list.push(Worth { month: month(at), value: now + moved });
        at = months_later(at, 1);
    }
    Ok(list)
}

#[derive(Serialize)]
pub struct Position {
    id: Id,
    account: Id,
    name: String,
    isin: String,
    pieces: f64,
    price: f64,
    paid: Option<f64>,
    pays: Pays,
}

/// The months a share paid out in during the last year and what one piece
/// brought each time.
#[derive(Serialize)]
struct Pays {
    months: Vec<i8>,
    each: f64,
}

/// Finds out which share a payout belongs to. Banks name the ISIN or the share
/// in the purpose, often on another account than the depot.
pub fn tie_payouts(db: &Connection) -> Result {
    db.execute(
        "UPDATE booking SET holding_id = h.id FROM holding h, (SELECT id, upper(name || ' ' || purpose) AS text FROM booking WHERE holding_id IS NULL AND amount > 0) t
         WHERE booking.id = t.id AND (instr(t.text, upper(h.isin)) OR length(h.name) > 3 AND instr(t.text, upper(h.name))) AND pays_out(t.text)",
        [],
    )?;
    Ok(())
}

/// Whether a text speaks of money a share pays out. Umlauts reach here in many
/// spellings, so only the letters around them count.
pub fn pays_out(text: &str) -> bool {
    let text = text.to_lowercase();
    let has = |start: &str, end: &str| text.split_once(start).is_some_and(|(_, rest)| rest.contains(end));
    ["dividend", "distribution", "coupon"].iter().any(|word| text.contains(word)) || has("aussch", "ttung") || has("ertr", "g") && !has("vertr", "g")
}

pub fn positions(db: &Connection, today: Date) -> Result<Vec<Position>> {
    let mut payouts = db.prepare("SELECT day, amount FROM booking WHERE holding_id = ? AND amount > 0 AND day > ? ORDER BY day")?;
    let mut read =
        db.prepare("SELECT id, account_id, name, isin, pieces, price, paid FROM holding WHERE account_id IN temp.visible ORDER BY pieces * price DESC")?;
    let list = read.query_map([], |r| {
        let (id, isin, pieces): (Id, String, f64) = (r.get(0)?, r.get(3)?, r.get(4)?);
        let paid = payouts.query_map(params![id, months_later(today, -12)], |p| Ok((p.get(0)?, p.get(1)?)))?.collect::<rusqlite::Result<Vec<(Date, i64)>>>()?;
        let mut months: Vec<i8> = paid.iter().map(|p| p.0.month()).collect();
        months.sort_unstable();
        months.dedup();
        let sum = paid.iter().map(|p| p.1).sum::<i64>() as f64 / 100.0;
        let each = if months.is_empty() || pieces == 0.0 { 0.0 } else { sum / months.len() as f64 / pieces };
        Ok(Position { id, account: r.get(1)?, name: r.get(2)?, isin, pieces, price: r.get(5)?, paid: r.get(6)?, pays: Pays { months, each } })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

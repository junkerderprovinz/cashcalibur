//! Shares and funds, what they pay out and which bookings are about them.

use std::collections::HashSet;

use jiff::civil::Date;
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::calendar::months_later;
use crate::error::Result;
use crate::ids::Id;
use crate::places;

#[derive(Serialize)]
pub struct Position {
    id: Id,
    account: Id,
    name: String,
    isin: String,
    /// None are left of a share that was sold and still has bookings.
    pieces: f64,
    price: f64,
    paid: Option<f64>,
    pays: Pays,
}

/// The months a share paid out in since this month a year ago and what one
/// piece brought each time.
#[derive(Serialize, Default)]
struct Pays {
    months: Vec<i8>,
    each: f64,
}

pub fn positions(db: &Connection, today: Date) -> Result<Vec<Position>> {
    let mut payouts = db.prepare(
        "SELECT CAST(substr(day, 6, 2) AS INTEGER), sum(amount) > 0, coalesce(sum(amount / 100.0 / coalesce(held, ?3)), 0)
         FROM temp.seen_booking WHERE holding_id = ?1 AND day >= ?2 GROUP BY substr(day, 1, 7)",
    )?;
    let mut read =
        db.prepare("SELECT id, account_id, name, isin, pieces, price, paid FROM holding WHERE account_id IN temp.visible ORDER BY pieces * price DESC")?;
    let list = read.query_map([], |r| {
        let (id, pieces): (Id, f64) = (r.get(0)?, r.get(4)?);
        let since = months_later(today, -12).first_of_month();
        let dates = payouts.query_map(params![id, since, pieces], |p| Ok((p.get(0)?, p.get(1)?, p.get(2)?)))?;
        let pays = pays(&dates.collect::<rusqlite::Result<Vec<_>>>()?);
        Ok(Position { id, account: r.get(1)?, name: r.get(2)?, isin: r.get(3)?, pieces, price: r.get(5)?, paid: r.get(6)?, pays })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Every date has its month, whether something was left of the payout after
/// what was taken back, and what that was for one piece.
fn pays(dates: &[(i8, bool, f64)]) -> Pays {
    let mut months: Vec<i8> = dates.iter().filter(|d| d.1).map(|d| d.0).collect();
    if months.is_empty() {
        return Pays::default();
    }
    let each = dates.iter().map(|d| d.2).sum::<f64>() / months.len() as f64;
    months.sort_unstable();
    months.dedup();
    Pays { months, each: each.max(0.0) }
}

/// A share as it is looked for in the text of a booking, in lower case.
struct Share {
    id: Id,
    account: Id,
    /// Some services only know the sign it is traded by.
    isin: String,
    name: String,
    pieces: f64,
}

impl Share {
    /// Those with the most pieces come last.
    fn all(db: &Connection) -> Result<Vec<Share>> {
        let mut read =
            db.prepare("SELECT id, account_id, fold(isin), fold(name), pieces FROM holding WHERE account_id IN temp.visible ORDER BY pieces, id DESC")?;
        let list = read.query_map([], |r| {
            let name: String = r.get(3)?;
            let name = name.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
            Ok(Share { id: r.get(0)?, account: r.get(1)?, isin: r.get(2)?, name, pieces: r.get(4)? })
        })?;
        Ok(list.collect::<rusqlite::Result<_>>()?)
    }

    /// How sure it is that a text means this share: whether it has the ISIN, and
    /// how long the name is that it has.
    fn named_in(&self, text: &str) -> Option<(bool, usize)> {
        if is_isin(&self.isin) {
            if text.contains(&self.isin) {
                return Some((true, 0));
            }
            if text.split(|c: char| !c.is_alphanumeric()).any(is_isin) {
                return None;
            }
        }
        let long = |name: &str| has_word(text, name).then_some(name.len());
        long(&self.isin).max(long(&self.name).filter(|len| *len > 3)).map(|len| (false, len))
    }
}

/// The last digit is a checksum, which tells an ISIN from the reference of a
/// bank that looks like one.
fn is_isin(word: &str) -> bool {
    let b = word.as_bytes();
    if b.len() != 12 || !b[..2].iter().all(u8::is_ascii_lowercase) || !b[2..].iter().all(u8::is_ascii_alphanumeric) || !b[11].is_ascii_digit() {
        return false;
    }
    let digits: String = word.chars().filter_map(|c| c.to_digit(36)).map(|n| n.to_string()).collect();
    let sum: u32 = digits.bytes().rev().zip([1, 2].into_iter().cycle()).map(|(d, times)| u32::from(d - b'0') * times).map(|n| n / 10 + n % 10).sum();
    sum.is_multiple_of(10)
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| !text[..at].ends_with(char::is_alphanumeric) && !text[at + word.len()..].starts_with(char::is_alphanumeric))
}

/// Whether a text speaks of a payout or of one that is taken back. The word for
/// it can also be a part of the name of a fund somebody buys or sells.
pub fn is_payout(text: &str, amount: i64) -> bool {
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    let paid = has(&["dividend", "ausschüttung", "ausschuettung", "ausschuttung", "distribution", "coupon"])
        || has(&["ertrag", "erträg", "ertraeg"]) && !has(&["vertrag", "verträg", "vertraeg"]);
    let undone = has(&["storn", "korrektur", "rückbuch", "rueckbuch", "revers", "cancel"]);
    paid && !has(&["kauf", "wertpapierabrechnung", "übertrag", "uebertrag"]) && (amount > 0 || undone)
}

/// Finds out which share a booking is about and whether it is a payout. Banks
/// name the ISIN or the share in the purpose, often on another account than the
/// depot. Whoever holds that account has to see the depot.
pub fn tie(db: &Connection) -> Result {
    let shares = Share::all(db)?;
    if shares.is_empty() {
        return Ok(());
    }
    let mut read = db.prepare(
        "SELECT id, account_id, fold(name || ' ' || purpose), amount FROM temp.seen_booking
         WHERE holding_id IS NULL AND trade_id IS NULL AND route_from IS NULL AND NOT fix",
    )?;
    let loose = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<Vec<(Id, Id, String, i64)>>>()?;
    let mut read = db.prepare("SELECT a.id, r.account_id FROM account a JOIN temp.reach r ON r.person_id = a.holder")?;
    let known = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<HashSet<(Id, Id)>>>()?;
    let income = places::fixed(db, "in")?;
    for (id, account, text, amount) in loose {
        let named = shares
            .iter()
            .filter(|s| known.contains(&(account, s.account)))
            .filter_map(|s| s.named_in(&text).map(|(by_isin, len)| (s, (by_isin, s.account == account, len))));
        let Some((share, (by_isin, ..))) = named.max_by_key(|n| n.1) else { continue };
        if is_payout(&text, amount) {
            db.execute(
                "UPDATE booking SET holding_id = ?1, held = nullif(?2, 0), category_id = iif(amount < 0, coalesce(category_id, ?3), category_id) WHERE id = ?4",
                params![share.id, share.pieces, income, id],
            )?;
        } else if by_isin || text.contains("wertpapier") || text.contains("sparplan") {
            db.execute("UPDATE booking SET trade_id = ? WHERE id = ?", [share.id, id])?;
        }
    }
    Ok(())
}

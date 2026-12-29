//! Debits that may belong to a contract but do not follow it by themselves, for
//! whoever made the contract to say so.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use crate::calendar::{days_between, days_later, in_step, month_due};
use crate::contracts;
use crate::error::{Error, Result};
use crate::ids::Id;

struct Stray {
    id: Id,
    day: Date,
    amount: i64,
    account: Id,
}

/// The debits of the last year that belong to no contract, by their payee and
/// newest first.
pub struct Strays(BTreeMap<String, Vec<Stray>>);

struct Sought {
    payee: String,
    price: i64,
    day: i8,
    every: i32,
    since: String,
    until: Option<String>,
}

impl Strays {
    pub fn of(db: &Connection, today: Date) -> Result<Strays> {
        let mut read = db.prepare(
            "SELECT payee_key, id, day, coalesce(split_sum, amount), account_id FROM spending
             WHERE contract_id IS NULL AND amount < 0 AND day BETWEEN ? AND ? AND account_id IN temp.visible AND route_from IS NULL AND NOT fix
                   AND coalesce(split_of, id) = id ORDER BY day DESC, id DESC",
        )?;
        let mut rows = read.query([days_later(today, -400), today])?;
        let mut all: BTreeMap<String, Vec<Stray>> = BTreeMap::new();
        while let Some(r) = rows.next()? {
            let stray = Stray { id: r.get(1)?, day: r.get(2)?, amount: r.get(3)?, account: r.get(4)? };
            all.entry(r.get(0)?).or_default().push(stray);
        }
        Ok(Strays(all))
    }

    /// Those that come where a debit of this contract is missing, the newest of
    /// every account. Only whoever made the contract gets any.
    pub fn fitting(&self, db: &Connection, contract: i64) -> Result<Vec<Id>> {
        let sql = "SELECT payee_key, price, day, every, since, until FROM temp.seen_contract WHERE id = ? AND made_by = (SELECT person_id FROM temp.me)";
        let sought = db.query_row(sql, [contract], |r| {
            Ok(Sought { payee: r.get(0)?, price: r.get(1)?, day: r.get(2)?, every: r.get(3)?, since: r.get(4)?, until: r.get(5)? })
        });
        let Some(c) = sought.optional()? else { return Ok(vec![]) };
        let near = |s: &&Stray| contracts::fits(s.amount, c.price) && c.until.as_ref().is_none_or(|until| month_due(s.day, c.day) <= *until);
        let mut near: Vec<&Stray> = self.0.iter().filter(|(payee, _)| alike(payee, &c.payee)).flat_map(|(_, strays)| strays.iter().filter(near)).collect();
        if near.is_empty() {
            return Ok(vec![]);
        }
        let mut paid = db.prepare("SELECT day FROM temp.seen_booking WHERE contract_id = ?")?;
        let paid = paid.query_map([contract], |r| r.get(0))?.collect::<rusqlite::Result<Vec<Date>>>()?;
        let first: Option<Date> = format!("{}-{:02}", c.since, c.day.min(28)).parse().ok();
        near.retain(|s| match paid.iter().min_by_key(|day| days_between(**day, s.day).abs()) {
            Some(nearest) => days_between(*nearest, s.day).abs() >= c.every * 15 && in_step(s.day, *nearest, c.every),
            None => first.is_some_and(|first| in_step(s.day, first, c.every)),
        });
        near.sort_by_key(|s| (s.account, std::cmp::Reverse((s.day, s.id))));
        near.dedup_by_key(|s| s.account);
        Ok(near.iter().map(|s| s.id).collect())
    }
}

/// Whether one payee has all the words of the other.
fn alike(a: &str, b: &str) -> bool {
    let holds = |all: &str, some: &str| some.split(' ').all(|word| all.split(' ').any(|w| w == word));
    holds(a, b) || holds(b, a)
}

/// Ties a debit to a contract it fits, which others of that payee and account
/// then follow.
pub fn tie(db: &Connection, name: &str, booking: Id, today: Date) -> Result {
    let contract = contracts::find(db, name)?;
    if !Strays::of(db, today)?.fitting(db, contract)?.contains(&booking) {
        return Err(Error::NotFound);
    }
    db.execute("UPDATE booking SET contract_id = ? WHERE id = ?", params![contract, booking])?;
    contracts::settle_price(db, Some(contract))?;
    contracts::link(db)
}

#[cfg(test)]
mod tests {
    use super::alike;

    #[test]
    fn payees_are_alike_when_one_only_says_more() {
        assert!(alike("stadtwerke nord", "stadtwerke nord strom") && alike("strom", "strom"));
        assert!(!alike("stadtwerke nord", "stadtwerke sued") && !alike("stadt", "stadtwerke"));
    }
}

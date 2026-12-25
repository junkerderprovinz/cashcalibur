//! Finds what comes back regularly: contracts the user has not named yet, and
//! the salary the free money has to last until.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::calendar::{days_between, days_later, first_due, month, next_due};
use crate::contracts::Contract;
use crate::error::Result;
use crate::ids::Id;
use crate::places::Place;

pub struct Candidate {
    pub key: String,
    pub name: String,
    pub amount: i64,
    pub day: i8,
    pub every: i32,
    pub since: Date,
    pub category: Option<i64>,
    account: Id,
}

impl Candidate {
    pub fn into_contract(self, db: &Connection) -> Result<Contract> {
        let place = self.category.map(|c| Place::of(db, c)).transpose()?;
        let (category, sub) = place.map_or((None, None), |p| (Some(p.category), p.sub));
        Ok(Contract {
            id: None,
            name: self.name,
            amount: self.amount,
            before: None,
            day: self.day,
            category,
            sub,
            from: month(self.since),
            until: None,
            every: self.every,
            reserve: false,
            notice: String::new(),
            remind: false,
            remind_in: None,
            remind_from: None,
            papers: None,
            account: Some(self.account),
        })
    }
}

/// A booking that is still to come.
#[derive(Serialize)]
pub struct Expected {
    pub day: Date,
    pub name: String,
    pub amount: i64,
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    pub account: Option<Id>,
}

struct Seen {
    name: String,
    day: Date,
    amount: i64,
    category: Option<i64>,
    account: Id,
}

/// The contracts to offer.
pub fn candidates(db: &Connection, today: Date) -> Result<Vec<Candidate>> {
    let mut list = regular(db, today)?;
    let mut declined = db.prepare("SELECT payee_key FROM no_contract")?;
    let declined = declined.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<HashSet<String>>>()?;
    list.retain(|c| !declined.contains(&c.key));
    Ok(list)
}

/// Every regular payment that belongs to no contract, declined ones included.
pub fn regular(db: &Connection, today: Date) -> Result<Vec<Candidate>> {
    let groups = groups(
        db,
        "SELECT payee_key, name, day, amount, category_id, account_id FROM spending
         WHERE amount < 0 AND contract_id IS NULL AND day >= ? AND account_id IN temp.visible
           AND payee_key NOT IN (SELECT payee_key FROM contract)
         ORDER BY day",
        days_later(today, -400),
    )?;
    let mut regular: Vec<_> = groups
        .into_iter()
        .filter_map(|(key, seen)| {
            let every = rhythm(&seen)?;
            let last = seen.last()?;
            let enough = if every == 12 { 2 } else { 3 };
            let steady = seen.iter().all(|s| (s.amount - last.amount).abs() * 4 <= last.amount.abs());
            let current = days_between(last.day, today) <= every * 31 + 10;
            (seen.len() >= enough && steady && current).then(|| Candidate {
                key,
                name: last.name.clone(),
                amount: -last.amount,
                day: usual_day(&seen),
                every,
                since: seen[0].day,
                category: last.category,
                account: last.account,
            })
        })
        .collect();
    regular.sort_by_key(|c: &Candidate| Reverse(c.amount / i64::from(c.every)));
    Ok(regular)
}

/// The largest regular income, when it comes next.
fn salary(db: &Connection, today: Date) -> Result<Option<Expected>> {
    let groups = groups(
        db,
        "SELECT b.payee_key, b.name, b.day, b.amount, b.category_id, b.account_id
         FROM booking b JOIN category c ON c.id = b.category_id
         WHERE c.kind = 'in' AND b.amount > 0 AND b.day >= ? AND b.account_id IN temp.visible ORDER BY b.day",
        days_later(today, -200),
    )?;
    let regular = groups.into_values().filter(|seen| rhythm(seen) == Some(1) && seen.last().is_some_and(|last| days_between(last.day, today) <= 45));
    let Some(seen) = regular.max_by_key(|seen| seen.last().map(|l| l.amount)) else { return Ok(None) };
    let last = &seen[seen.len() - 1];
    let day = next_due(Some(last.day), usual_day(&seen), 1, today);
    expected(db, day, today, last.name.clone(), last.amount, last.category, None, Some(last.account)).map(Some)
}

/// What the contracts will take and the salary will bring until the end of the
/// month or the next payday, whichever is later.
pub fn upcoming(db: &Connection, today: Date) -> Result<Vec<Expected>> {
    let salary = salary(db, today)?;
    let until = today.last_of_month().max(salary.as_ref().map_or(today, |s| s.day));
    let mut read = db.prepare("SELECT id, name, amount, day, every, category_id, since, until FROM temp.seen_contract")?;
    let mut rows = read.query([])?;
    let mut list: Vec<Expected> = salary.into_iter().collect();
    while let Some(r) = rows.next()? {
        let last = last_booking(db, r.get(0)?)?;
        let (day, every, since): (i8, i32, String) = (r.get(3)?, r.get(4)?, r.get(6)?);
        let next = match last {
            Some((last, _)) => next_due(Some(last), day, every, today),
            // Without a booking the rhythm counts from the first month.
            None => match format!("{since}-01").parse::<Date>() {
                Ok(first) => first_due(first, day, every, today),
                Err(_) => next_due(None, day, every, today),
            },
        };
        let over = r.get::<_, Option<String>>(7)?.is_some_and(|end| month(next) > end);
        if next <= until && !over {
            let name: String = r.get(1)?;
            list.push(expected(db, next, today, name.clone(), -r.get::<_, i64>(2)?, r.get(5)?, Some(name), last.map(|l| l.1))?);
        }
    }
    list.sort_by_key(|e| e.day);
    Ok(list)
}

/// What is put aside each month for contracts that come less often. One that is
/// due anyway is not counted a second time.
pub fn put_aside(db: &Connection, due: &[&Expected]) -> Result<i64> {
    let mut read = db.prepare("SELECT name, amount / every FROM temp.seen_contract WHERE reserve AND every > 1")?;
    let list = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(String, i64)>>>()?;
    Ok(list.iter().filter(|(name, _)| !due.iter().any(|e| e.contract.as_ref() == Some(name))).map(|(_, amount)| amount).sum())
}

#[allow(clippy::too_many_arguments)]
fn expected(
    db: &Connection,
    day: Date,
    today: Date,
    name: String,
    amount: i64,
    category: Option<i64>,
    contract: Option<String>,
    account: Option<Id>,
) -> Result<Expected> {
    let place = category.map(|c| Place::of(db, c)).transpose()?;
    let (category, sub) = place.map_or((None, None), |p| (Some(p.category), p.sub));
    Ok(Expected { day: day.max(days_later(today, 1)), name, amount, category, sub, contract, account })
}

pub fn last_booking(db: &Connection, contract: i64) -> Result<Option<(Date, Id)>> {
    let sql = "SELECT day, account_id FROM temp.seen_booking WHERE contract_id = ? ORDER BY day DESC LIMIT 1";
    Ok(db.query_row(sql, [contract], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
}

fn groups(db: &Connection, sql: &str, from: Date) -> Result<BTreeMap<String, Vec<Seen>>> {
    let mut groups: BTreeMap<String, Vec<Seen>> = BTreeMap::new();
    let mut read = db.prepare(sql)?;
    let mut rows = read.query(params![from])?;
    while let Some(r) = rows.next()? {
        let seen = Seen { name: r.get(1)?, day: r.get(2)?, amount: r.get(3)?, category: r.get(4)?, account: r.get(5)? };
        groups.entry(r.get(0)?).or_default().push(seen);
    }
    Ok(groups)
}

/// Every how many months these come, if they come regularly at all.
fn rhythm(seen: &[Seen]) -> Option<i32> {
    let gaps = || seen.windows(2).map(|w| days_between(w[0].day, w[1].day));
    gaps().next()?;
    [(1, 25..=36), (3, 84..=98), (6, 174..=190), (12, 350..=380)].into_iter().find(|(_, days)| gaps().all(|g| days.contains(&g))).map(|(every, _)| every)
}

fn usual_day(seen: &[Seen]) -> i8 {
    let mut days: Vec<i8> = seen.iter().map(|s| s.day.day()).collect();
    days.sort_unstable();
    days[days.len() / 2]
}

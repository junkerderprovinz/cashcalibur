//! Finds what comes back regularly: contracts the user has not named yet, and
//! the salary the free money has to last until.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

use jiff::civil::Date;
use rusqlite::{Connection, Params};
use serde::Serialize;

use crate::calendar::{days_between, days_later, month, next_due};
use crate::contracts::{Contract, fits};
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
    /// The day and the account of the latest.
    pub last: Date,
    pub account: Id,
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
            next: None,
            saved: None,
            start: None,
            term: None,
            notice: String::new(),
            remind: false,
            remind_in: None,
            remind_from: None,
            papers: None,
            account: Some(self.account),
            with: None,
            theirs: false,
            fitting: vec![],
        })
    }
}

/// A booking that is still to come.
#[derive(Serialize)]
pub struct Expected {
    /// Tomorrow at the earliest.
    pub day: Date,
    /// The regular day, which has passed while the booking is late.
    pub due: Date,
    pub name: String,
    pub amount: i64,
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    pub account: Option<Id>,
}

pub struct Seen {
    name: String,
    day: Date,
    amount: i64,
    category: Option<i64>,
    account: Id,
}

/// The contracts to offer.
pub fn candidates(db: &Connection, today: Date) -> Result<Vec<Candidate>> {
    let mut list = regular(db, today)?;
    let mut declined = db.prepare("SELECT payee_key FROM no_contract WHERE person_id = (SELECT person_id FROM temp.me)")?;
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
           AND payee_key NOT IN (SELECT payee_key FROM temp.seen_contract)
         ORDER BY day",
        [days_later(today, -400)],
    )?;
    Ok(steady(groups.iter().map(|(key, seen)| (key, seen.iter().collect())), today))
}

/// The payments of the last year that belong to no contract, by their payee.
pub fn loose(db: &Connection, today: Date) -> Result<BTreeMap<String, Vec<Seen>>> {
    groups(
        db,
        "SELECT payee_key, name, day, coalesce(split_sum, amount), category_id, account_id FROM spending
         WHERE contract_id IS NULL AND day >= ? AND account_id IN temp.visible AND route_from IS NULL AND coalesce(split_of, id) = id ORDER BY day",
        [days_later(today, -400)],
    )
}

/// Those of them that are regular and fit a price, even if their payee takes
/// other amounts besides.
pub fn near(loose: &BTreeMap<String, Vec<Seen>>, price: i64, today: Date) -> Vec<Candidate> {
    steady(loose.iter().map(|(key, seen)| (key, seen.iter().filter(|s| fits(s.amount, price)).collect())), today)
}

fn steady<'a>(groups: impl Iterator<Item = (&'a String, Vec<&'a Seen>)>, today: Date) -> Vec<Candidate> {
    let mut regular: Vec<_> = groups
        .filter_map(|(key, seen)| {
            let every = rhythm(&seen)?;
            let last = seen.last()?;
            let enough = if every == 12 { 2 } else { 3 };
            let steady = seen.iter().all(|s| (s.amount - last.amount).abs() * 4 <= last.amount.abs());
            let current = days_between(last.day, today) <= every * 31 + 10;
            (seen.len() >= enough && steady && current).then(|| Candidate {
                key: key.clone(),
                name: last.name.clone(),
                amount: -last.amount,
                day: usual_day(seen.iter().copied()),
                every,
                since: seen[0].day,
                category: last.category,
                last: last.day,
                account: last.account,
            })
        })
        .collect();
    regular.sort_by_key(|c: &Candidate| Reverse(c.amount / i64::from(c.every)));
    regular
}

/// The most days between two salaries, after one that came half a month early.
const LONGEST: i32 = 47;

/// The largest regular income, when it comes next. One on an account that
/// somebody else shares counts only without one of their own.
fn salary(db: &Connection, today: Date) -> Result<Option<Expected>> {
    let groups = groups(
        db,
        "SELECT b.payee_key, b.name, b.day, b.amount, b.category_id, b.account_id
         FROM booking b JOIN category c ON c.id = b.category_id
         WHERE c.kind = 'in' AND b.amount > 0 AND b.day >= ? AND b.account_id IN temp.visible ORDER BY b.day",
        [days_later(today, -200)],
    )?;
    let regular = groups.into_values().filter_map(monthly).filter(|(last, _)| days_between(last.day, today) <= LONGEST);
    let mut mine = db.prepare("SELECT EXISTS (SELECT 1 FROM account a, temp.me WHERE a.id = ? AND a.holder = me.person_id)")?;
    let mut ranked = vec![];
    for (last, day) in regular {
        ranked.push((mine.query_row([last.account], |r| r.get::<_, bool>(0))?, last, day));
    }
    let Some((_, last, day)) = ranked.into_iter().max_by_key(|(mine, last, _)| (*mine, last.amount)) else { return Ok(None) };
    let due = next_due(last.day, day, 1, today);
    let place = last.category.map(|c| Place::of(db, c)).transpose()?;
    let (category, sub) = place.map_or((None, None), |p| (Some(p.category), p.sub));
    Ok(Some(Expected {
        day: due.max(days_later(today, 1)),
        due,
        name: last.name,
        amount: last.amount,
        category,
        sub,
        contract: None,
        account: Some(last.account),
    }))
}

/// The latest of the monthly payments with its usual amount, and their usual
/// day. What an employer pays besides them is left out, unless so much of it is
/// as large as they are that nothing here comes monthly.
fn monthly(seen: Vec<Seen>) -> Option<(Seen, i8)> {
    let mut largest: BTreeMap<String, i64> = BTreeMap::new();
    for s in &seen {
        let most = largest.entry(month(s.day)).or_default();
        *most = s.amount.max(*most);
    }
    let usual = middle(largest.into_values());
    let off = |s: &Seen| (s.amount - usual).abs();
    let large: Vec<Seen> = seen.into_iter().filter(|s| s.amount * 2 >= usual).collect();
    let all = large.len();
    let mut kept: Vec<Seen> = vec![];
    for s in large {
        match kept.last_mut() {
            Some(last) if days_between(last.day, s.day) < 15 => {
                if off(&s) < off(last) {
                    *last = s;
                }
            }
            _ => kept.push(s),
        }
    }
    let gaps: Vec<i32> = kept.windows(2).map(|w| days_between(w[0].day, w[1].day)).collect();
    if gaps.is_empty() || (all - kept.len()) * 3 > kept.len() || gaps.iter().any(|g| *g > LONGEST) || !(25..=36).contains(&middle(gaps.iter().copied())) {
        return None;
    }
    let day = usual_day(kept.iter());
    let amount = kept.iter().rev().map(|s| s.amount).find(|a| a * 2 <= usual * 3)?;
    Some((Seen { amount, ..kept.pop()? }, day))
}

/// What the contracts will take and the salary will bring until the end of the
/// month or the next payday, whichever is later.
pub fn upcoming(db: &Connection, contracts: &[Contract], today: Date) -> Result<Vec<Expected>> {
    let salary = salary(db, today)?;
    let until = today.last_of_month().max(salary.as_ref().map_or(today, |s| s.day));
    let debits = contracts.iter().filter_map(|c| {
        let due = c.next.filter(|due| *due <= until)?;
        Some(Expected {
            day: due.max(days_later(today, 1)),
            due,
            name: c.name.clone(),
            amount: -c.amount,
            category: c.category.clone(),
            sub: c.sub.clone(),
            contract: Some(c.name.clone()),
            account: c.account,
        })
    });
    let mut list: Vec<Expected> = salary.into_iter().chain(debits).collect();
    list.sort_by_key(|e| e.day);
    Ok(list)
}

fn groups(db: &Connection, sql: &str, with: impl Params) -> Result<BTreeMap<String, Vec<Seen>>> {
    let mut groups: BTreeMap<String, Vec<Seen>> = BTreeMap::new();
    let mut read = db.prepare(sql)?;
    let mut rows = read.query(with)?;
    while let Some(r) = rows.next()? {
        let seen = Seen { name: r.get(1)?, day: r.get(2)?, amount: r.get(3)?, category: r.get(4)?, account: r.get(5)? };
        groups.entry(r.get(0)?).or_default().push(seen);
    }
    Ok(groups)
}

/// Every how many months these come, if they come regularly at all.
fn rhythm(seen: &[&Seen]) -> Option<i32> {
    let gaps = || seen.windows(2).map(|w| days_between(w[0].day, w[1].day));
    gaps().next()?;
    [(1, 25..=36), (3, 84..=98), (6, 174..=190), (12, 350..=380)].into_iter().find(|(_, days)| gaps().all(|g| days.contains(&g))).map(|(every, _)| every)
}

fn usual_day<'a>(seen: impl Iterator<Item = &'a Seen>) -> i8 {
    middle(seen.map(|s| s.day.day()))
}

fn middle<T: Copy + Ord>(list: impl Iterator<Item = T>) -> T {
    let mut list: Vec<T> = list.collect();
    list.sort_unstable();
    list[list.len() / 2]
}

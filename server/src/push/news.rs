//! What is worth a message.

use jiff::civil::Date;
use rusqlite::{Connection, params};
use serde_json::{Map, Value, json};

use crate::auth::Who;
use crate::calendar::{days_later, month, months_later, moved};
use crate::error::Result;
use crate::free::Free;
use crate::ids::Id;
use crate::notice::{deadline, term_deadline, term_end};
use crate::{contracts, people, rates, settings};

pub struct News {
    /// The same for the same event, which is told only once.
    pub key: String,
    pub code: &'static str,
    pub values: Value,
}

/// A higher price stays news for this long.
const FRESH: i32 = 14;
/// A bank asks again a week before the access ends.
const AHEAD: i32 = 7;
/// The first days of a month, in which the last one is looked back on.
const LOOK_BACK: i8 = 7;

/// What a person wants to know about, from the accounts they see. Needs the
/// database as `App::read` gives it.
pub fn of(db: &Connection, who: &Who, today: Date) -> Result<Vec<News>> {
    let wanted = people::prefs(db, who)?.remove("notify").unwrap_or_default();
    let wants = |name: &str| wanted[name].as_bool().unwrap_or(!["review", "pot"].contains(&name));
    let mut list = reminders(db, today)?;
    list.extend(guarantees(db, today)?);
    if wants("low") {
        list.extend(low(db, today)?);
    }
    if wants("limit") {
        list.extend(limits(db, today)?);
    }
    if wants("price") {
        list.extend(prices(db, today)?);
    }
    if wants("access") {
        list.extend(accesses(db, today)?);
    }
    if wants("review") {
        list.extend(review(db, today)?);
    }
    if wants("pot") {
        list.extend(common(db, today)?);
    }
    Ok(list)
}

/// The part of it that no browser of the person was told yet.
pub fn untold(db: &Connection, who: &Who, today: Date) -> Result<Vec<News>> {
    let mut told = db.prepare("SELECT EXISTS (SELECT 1 FROM told WHERE person_id = ? AND event = ?)")?;
    let mut new = vec![];
    for news in of(db, who, today)? {
        if !told.query_row(params![who.person, news.key], |r| r.get(0))? {
            new.push(news);
        }
    }
    Ok(new)
}

/// The money on the main account does not cover what is due before the next
/// income and what is put aside for the yearly contracts.
fn low(db: &Connection, today: Date) -> Result<Option<News>> {
    let free = Free::of(db, &contracts::list(db, today)?, today)?;
    if free.account.is_none() || free.left >= 0 {
        return Ok(None);
    }
    // A salary that is late moves on every day and is still the same one.
    let key = format!("low:{}", free.salary.as_ref().map_or(free.until, |s| s.due));
    Ok(Some(News { key, code: "low", values: json!({ "left": free.left, "until": free.until, "currency": rates::main(db)? }) }))
}

fn limits(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read = db.prepare(
        "SELECT c.id, c.name, l.amount, -sum(s.counts) FROM category c JOIN spending s ON s.top_id = c.id
             JOIN monthly_limit l ON l.category_id = c.id AND l.person_id = (SELECT person_id FROM temp.me)
         WHERE l.amount > 0 AND s.account_id IN temp.visible AND substr(s.day, 1, 7) = ?1 AND s.day <= ?2
         GROUP BY c.id HAVING -sum(s.counts) >= l.amount ORDER BY c.position",
    )?;
    let currency = rates::main(db)?;
    let list = read.query_map(params![month(today), today], |r| {
        let values = json!({ "category": r.get::<_, String>(1)?, "limit": r.get::<_, i64>(2)?, "spent": r.get::<_, i64>(3)?, "currency": currency });
        Ok(News { key: format!("limit:{}:{}", r.get::<_, Id>(0)?, month(today)), code: "limit", values })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

fn prices(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read = db.prepare("SELECT id, shown, every FROM temp.seen_contract ORDER BY shown")?;
    let mut rows = read.query([])?;
    let currency = rates::main(db)?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let Some(new) = contracts::change(db, r.get(0)?, r.get(2)?)? else { continue };
        if new.amount > new.before.amount && new.day >= days_later(today, -FRESH) {
            let values = json!({ "contract": r.get::<_, String>(1)?, "amount": new.amount, "before": new.before.amount, "currency": currency });
            list.push(News { key: format!("price:{}", new.id), code: "price", values });
        }
    }
    Ok(list)
}

fn accesses(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read =
        db.prepare("SELECT id, name, valid_until FROM bank WHERE holder = (SELECT person_id FROM temp.me) AND substr(valid_until, 1, 10) <= ? ORDER BY id")?;
    let list = read.query_map([days_later(today, AHEAD)], |r| {
        let (id, until): (Id, String) = (r.get(0)?, r.get(2)?);
        Ok(News { key: format!("access:{id}:{until}"), code: "access", values: json!({ "bank": r.get::<_, String>(1)?, "until": until }) })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// What somebody else has just paid for this person too.
fn common(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read = db.prepare(
        "SELECT c.id, h.name, b.name, m.amount, (SELECT sum(amount) FROM portion WHERE common_id = c.id)
         FROM common c JOIN booking b ON b.id = c.booking_id JOIN account a ON a.id = b.account_id JOIN person h ON h.id = a.holder
         JOIN portion m ON m.common_id = c.id AND m.person_id = (SELECT person_id FROM temp.me)
         WHERE h.id <> m.person_id AND c.added >= ? ORDER BY c.id",
    )?;
    let currency = rates::main(db)?;
    let list = read.query_map([days_later(today, -1)], |r| {
        let (id, by, name): (Id, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        let values = json!({ "by": by, "name": name, "mine": r.get::<_, i64>(3)?, "amount": r.get::<_, i64>(4)?, "currency": currency });
        Ok(News { key: format!("pot:{id}"), code: "pot", values })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Contracts the user wants to be reminded of, before the last day to cancel
/// or some time after they asked. The client marks a time of the user's own as
/// `-3w` before a deadline and as `+5m` without one.
fn reminders(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read = db.prepare(
        "SELECT id, shown, notice, coalesce(remind_in, ''), remind_from, start, term FROM temp.seen_contract WHERE remind AND until IS NULL ORDER BY id",
    )?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let (id, name, notice, after): (Id, String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        let term = term_end(r.get(5)?, r.get(6)?);
        let by = deadline(&notice, term, today);
        let day = match by {
            Some(by) => {
                let picked = after.strip_prefix('-').or(["7", "14", "2m"].into_iter().find(|id| *id == after));
                picked.and_then(|period| moved(by, period, -1)).unwrap_or_else(|| months_later(by, -1))
            }
            None => {
                let Some(from) = r.get::<_, Option<String>>(4)?.and_then(|d| d.parse().ok()) else { continue };
                // One that was asked for in time for the end of the term does not come again after it.
                if term.and_then(|end| term_deadline(&notice, end)).is_some_and(|by| from <= by) {
                    continue;
                }
                // Anything else was picked for a deadline this contract does not have.
                let picked = after.strip_prefix('+').or(["1m", "6m", "12m"].into_iter().find(|id| *id == after));
                picked.and_then(|period| moved(from, period, 1)).unwrap_or_else(|| months_later(from, 3))
            }
        };
        if day <= today {
            list.push(News { key: format!("remind:{id}:{day}"), code: "remind", values: json!({ "contract": name, "by": by }) });
        }
    }
    Ok(list)
}

/// Guarantees that end within a month.
fn guarantees(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read = db.prepare("SELECT id, name, guarantee FROM temp.seen_booking WHERE guarantee >= ? ORDER BY guarantee, id")?;
    let mut rows = read.query([today])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let (id, name, until): (Id, String, Date) = (r.get(0)?, r.get(1)?, r.get(2)?);
        if months_later(until, -1) <= today {
            list.push(News { key: format!("guarantee:{id}:{until}"), code: "guarantee", values: json!({ "name": name, "until": until }) });
        }
    }
    Ok(list)
}

/// The assistant's look back at a month, for whoever has one.
fn review(db: &Connection, today: Date) -> Result<Option<News>> {
    let ki: Map<String, Value> = settings::read(db, "ki")?.unwrap_or_default();
    let last = month(months_later(today, -1));
    let any = "SELECT assisted AND EXISTS (SELECT 1 FROM temp.seen_booking WHERE substr(day, 1, 7) = ?) FROM person WHERE id = (SELECT person_id FROM temp.me)";
    let ready = ki.get("on") == Some(&Value::Bool(true)) && today.day() <= LOOK_BACK && db.query_row(any, [&last], |r| r.get(0))?;
    Ok(ready.then(|| News { key: format!("review:{last}"), code: "review", values: json!({ "month": last }) }))
}

//! What is worth a message.

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};

use crate::auth::Who;
use crate::calendar::{days_later, month, months_later};
use crate::error::Result;
use crate::ids::Id;
use crate::{people, rates, recurring, settings};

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

/// What a person wants to know about and was not told yet, from the accounts
/// they see. Needs the database as `App::read` gives it.
pub fn of(db: &Connection, who: &Who, today: Date) -> Result<Vec<News>> {
    let wanted = people::prefs(db, who)?.remove("notify").unwrap_or_default();
    let wants = |name: &str| wanted[name].as_bool().unwrap_or(name != "review");
    let mut list = reminders(db, today)?;
    if wants("low") {
        list.extend(low(db, today)?);
    }
    if wants("limit") {
        list.extend(limits(db, today)?);
    }
    if wants("price") {
        list.extend(prices(db, today)?);
    }
    if wants("access") && who.owner {
        list.extend(accesses(db, today)?);
    }
    if wants("review") {
        list.extend(review(db, today)?);
    }
    let mut told = db.prepare("SELECT EXISTS (SELECT 1 FROM told WHERE person_id = ? AND event = ?)")?;
    let mut new = vec![];
    for news in list {
        if !told.query_row(params![who.person, news.key], |r| r.get(0))? {
            new.push(news);
        }
    }
    Ok(new)
}

/// The money on the main account does not cover what is due before the next
/// income and what is put aside for the yearly contracts.
fn low(db: &Connection, today: Date) -> Result<Option<News>> {
    let sql = "SELECT a.opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id), 0) FROM account a
               WHERE a.id IN temp.visible AND NOT a.archived AND coalesce(a.kind, '') NOT IN ('depot', 'krypto', 'sparen')
               ORDER BY a.kind IS 'giro' DESC, a.id LIMIT 1";
    let Some(balance) = db.query_row(sql, [], |r| r.get::<_, i64>(0)).optional()? else { return Ok(None) };
    let coming = recurring::upcoming(db, today)?;
    let payday = coming.iter().find(|e| e.contract.is_none() && e.amount > 0).map_or(days_later(today.last_of_month(), 1), |e| e.day);
    let due: Vec<_> = coming.iter().filter(|e| e.amount < 0 && e.day < payday).collect();
    let aside = recurring::put_aside(db, &due)?;
    let due: i64 = due.iter().map(|e| e.amount).sum();
    let left = balance + due - aside;
    if left >= 0 {
        return Ok(None);
    }
    Ok(Some(News { key: format!("low:{payday}"), code: "low", values: json!({ "left": left, "until": payday, "currency": rates::main(db)? }) }))
}

fn limits(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read = db.prepare(
        "SELECT c.id, c.name, c.monthly_limit, -sum(s.amount) FROM category c JOIN spending s ON s.top_id = c.id
         WHERE c.monthly_limit > 0 AND s.account_id IN temp.visible AND substr(s.day, 1, 7) = ?1
         GROUP BY c.id HAVING -sum(s.amount) >= c.monthly_limit ORDER BY c.position",
    )?;
    let currency = rates::main(db)?;
    let list = read.query_map([month(today)], |r| {
        let values = json!({ "category": r.get::<_, String>(1)?, "limit": r.get::<_, i64>(2)?, "spent": r.get::<_, i64>(3)?, "currency": currency });
        Ok(News { key: format!("limit:{}:{}", r.get::<_, Id>(0)?, month(today)), code: "limit", values })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

fn prices(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read = db.prepare(
        "SELECT id, name, now, before FROM (
             SELECT b.id, c.name, b.day, -b.amount AS now, -lead(b.amount) OVER last AS before, row_number() OVER last AS nth
             FROM temp.seen_booking b JOIN contract c ON c.id = b.contract_id WINDOW last AS (PARTITION BY c.id ORDER BY b.day DESC, b.id DESC))
         WHERE nth = 1 AND now > before AND day >= ? ORDER BY name",
    )?;
    let currency = rates::main(db)?;
    let list = read.query_map([days_later(today, -FRESH)], |r| {
        let values = json!({ "contract": r.get::<_, String>(1)?, "amount": r.get::<_, i64>(2)?, "before": r.get::<_, i64>(3)?, "currency": currency });
        Ok(News { key: format!("price:{}", r.get::<_, Id>(0)?), code: "price", values })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

fn accesses(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read = db.prepare("SELECT id, name, valid_until FROM bank WHERE substr(valid_until, 1, 10) <= ? ORDER BY id")?;
    let list = read.query_map([days_later(today, AHEAD)], |r| {
        let (id, until): (Id, String) = (r.get(0)?, r.get(2)?);
        Ok(News { key: format!("access:{id}:{until}"), code: "access", values: json!({ "bank": r.get::<_, String>(1)?, "until": until }) })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Contracts the user wants to be reminded of, before the last day to cancel
/// or some time after they asked.
fn reminders(db: &Connection, today: Date) -> Result<Vec<News>> {
    let mut read =
        db.prepare("SELECT id, name, notice, coalesce(remind_in, ''), remind_from FROM temp.seen_contract WHERE remind AND until IS NULL ORDER BY id")?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let (id, name, notice, after): (Id, String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        let by = deadline(&notice, today);
        let day = match by {
            Some(by) => match after.as_str() {
                "7" | "14" => days_later(by, if after == "7" { -7 } else { -14 }),
                "2m" => months_later(by, -2),
                _ => months_later(by, -1),
            },
            None => {
                let Some(from) = r.get::<_, Option<String>>(4)?.and_then(|d| d.parse().ok()) else { continue };
                // Anything else was picked for a deadline this contract does not have.
                let months = match after.as_str() {
                    "1m" => 1,
                    "6m" => 6,
                    "12m" => 12,
                    _ => 3,
                };
                months_later(from, months)
            }
        };
        if day <= today {
            list.push(News { key: format!("remind:{id}:{day}"), code: "remind", values: json!({ "contract": name, "by": by }) });
        }
    }
    Ok(list)
}

const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/// The last day to cancel a contract that ends once a year. The client writes
/// a notice as in `3 Monate zum Jahresende` or `1 Monat zum 15. März`.
fn deadline(notice: &str, today: Date) -> Option<Date> {
    let words: Vec<&str> = notice.split([' ', ',']).collect();
    let ahead = words.windows(2).find(|w| w[1].starts_with("Monat")).and_then(|w| w[0].parse::<u8>().ok()).map_or(0, i32::from);
    let end = if notice.contains("Jahresende") {
        Date::new(today.year(), 12, 31).ok()?
    } else {
        let at = words.windows(3).find(|w| w[0].eq_ignore_ascii_case("zum") && MONTHS.contains(&w[2]))?;
        let month = MONTHS.iter().position(|m| *m == at[2])? as i8 + 1;
        Date::new(today.year(), month, 1).ok()?.with().day(at[1].trim_end_matches('.').parse().ok()?).build().ok()?
    };
    let by = |end: Date| {
        let day = months_later(end, -ahead);
        if end == end.last_of_month() { day.last_of_month() } else { day }
    };
    [end, months_later(end, 12), months_later(end, 24)].into_iter().map(by).find(|by| *by >= today)
}

/// The assistant's look back at a month, for whoever has one.
fn review(db: &Connection, today: Date) -> Result<Option<News>> {
    let ki: Map<String, Value> = settings::read(db, "ki")?.unwrap_or_default();
    let last = month(months_later(today, -1));
    let any = "SELECT EXISTS (SELECT 1 FROM temp.seen_booking WHERE substr(day, 1, 7) = ?)";
    let ready = ki.get("on") == Some(&Value::Bool(true)) && today.day() <= LOOK_BACK && db.query_row(any, [&last], |r| r.get(0))?;
    Ok(ready.then(|| News { key: format!("review:{last}"), code: "review", values: json!({ "month": last }) }))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_notice_leads_to_the_last_day_to_cancel() {
        let today = date(2026, 12, 22);
        for (notice, by) in [
            ("3 Monate zum Jahresende", Some(date(2027, 9, 30))),
            ("Zum Jahresende", Some(date(2026, 12, 31))),
            ("1 Monat zum 15. März", Some(date(2027, 2, 15))),
            ("1 Monat zum 1. Januar", Some(date(2027, 12, 1))),
            ("Zum Monatsende", None),
            ("Jederzeit", None),
            ("", None),
        ] {
            assert_eq!(deadline(notice, today), by, "{notice}");
        }
    }
}

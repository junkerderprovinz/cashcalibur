use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::accounts;
use crate::error::{Error, Result};
use crate::ids::Id;

/// Money put aside for something, as a part of what lies on an account.
#[derive(Serialize, Deserialize)]
pub struct Goal {
    id: Option<Id>,
    pub name: String,
    art: String,
    pub target: i64,
    #[serde(skip_deserializing)]
    pub saved: i64,
    pub monthly: i64,
    account: Id,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    feeds: Vec<Feed>,
}

/// A recurring booking that adds to a goal by itself. Its key is the name and
/// the account, or for a transfer the name and both accounts.
#[derive(Serialize, Deserialize)]
struct Feed {
    key: String,
    amount: i64,
}

pub fn list(db: &Connection) -> Result<Vec<Goal>> {
    let mut read = db.prepare("SELECT id, name, art, target, saved, monthly, account_id FROM goal WHERE account_id IN temp.visible ORDER BY id")?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        let (feeds, hidden) = feeds(db, id)?;
        list.push(Goal {
            id: Some(id),
            name: r.get(1)?,
            art: r.get(2)?,
            target: r.get(3)?,
            saved: r.get(4)?,
            monthly: (r.get::<_, i64>(5)? - hidden).max(0),
            account: r.get(6)?,
            feeds,
        });
    }
    Ok(list)
}

/// What feeds a goal, as far as one sees the accounts it comes from, and the
/// sum of the rest.
fn feeds(db: &Connection, goal: Id) -> Result<(Vec<Feed>, i64)> {
    let account = db.query_row("SELECT account_id FROM goal WHERE id = ?", [goal], |r| r.get(0))?;
    let mut read = db.prepare("SELECT key, amount FROM feed WHERE goal_id = ?")?;
    let mut rows = read.query([goal])?;
    let (mut feeds, mut hidden) = (vec![], 0);
    while let Some(r) = rows.next()? {
        let feed = Feed { key: r.get(0)?, amount: r.get(1)? };
        if feed.is_seen(db, account)? {
            feeds.push(feed);
        } else {
            hidden += feed.amount;
        }
    }
    Ok((feeds, hidden))
}

impl Feed {
    /// `on` is the account the goal lies on.
    fn is_seen(&self, db: &Connection, on: Id) -> Result<bool> {
        let accounts = self.key.rsplit_once('|').map_or("", |(_, accounts)| accounts);
        // One that was deleted has only been left in the goals of whoever held it.
        let mut seen = db.prepare(
            "SELECT EXISTS (SELECT 1 FROM temp.visible WHERE account_id = CAST(?1 AS INTEGER)) OR NOT EXISTS (SELECT 1 FROM account WHERE id = CAST(?1 AS INTEGER))
                AND (SELECT holder FROM account WHERE id = ?2) = (SELECT person_id FROM temp.me)",
        )?;
        Ok(accounts.split('>').map(|a| seen.query_row(params![a, on], |r| r.get(0))).collect::<rusqlite::Result<Vec<bool>>>()?.into_iter().all(|s| s))
    }
}

fn must_see(db: &Connection, id: Id) -> Result {
    accounts::must_see(db, db.query_row("SELECT account_id FROM goal WHERE id = ?", [id], |r| r.get(0))?)
}

pub fn put(db: &Connection, goal: Goal) -> Result<Id> {
    accounts::must_see(db, goal.account)?;
    if goal.name.trim().is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    if goal.target < 0 || goal.monthly < 0 || goal.feeds.iter().any(|f| f.amount < 0) {
        return Err(Error::Invalid("amount_negative"));
    }
    let id = match goal.id {
        Some(id) => {
            must_see(db, id)?;
            id
        }
        None => {
            db.execute("INSERT INTO goal (account_id, name, art, target) VALUES (?, '', '', 0)", [goal.account])?;
            Id(db.last_insert_rowid())
        }
    };
    let (known, hidden) = feeds(db, id)?;
    // The sum that was shown comes back with every change.
    db.execute(
        "UPDATE goal SET account_id = ?1, name = ?2, art = ?3, target = ?4, monthly = iif(?5 = max(0, monthly - ?6), monthly, ?5 + ?6) WHERE id = ?7",
        params![goal.account, goal.name.trim(), goal.art, goal.target, goal.monthly, hidden, id],
    )?;
    for feed in known {
        db.execute("DELETE FROM feed WHERE goal_id = ? AND key = ?", params![id, feed.key])?;
    }
    for feed in goal.feeds {
        if feed.is_seen(db, goal.account)? {
            db.execute("INSERT INTO feed VALUES (?, ?, ?)", params![id, feed.key, feed.amount])?;
        }
    }
    Ok(id)
}

pub fn pay_in(db: &Connection, id: Id, amount: i64) -> Result {
    must_see(db, id)?;
    db.execute("UPDATE goal SET saved = max(0, saved + ?) WHERE id = ?", params![amount, id])?;
    Ok(())
}

pub fn remove(db: &Connection, id: Id) -> Result {
    must_see(db, id)?;
    db.execute("DELETE FROM goal WHERE id = ?", [id])?;
    Ok(())
}

/// Ends what an account that is about to go has added to the goals of others, who
/// would find its bookings named there.
pub fn forget_feeds(db: &Connection, account: Id) -> Result {
    let theirs = "goal_id IN (SELECT g.id FROM goal g JOIN account a ON a.id = g.account_id WHERE a.holder <> (SELECT holder FROM account WHERE id = ?1))
                  AND (key LIKE '%|' || ?1 OR key LIKE '%|' || ?1 || '>%' OR key LIKE '%>' || ?1)";
    db.execute(
        &format!("UPDATE goal SET monthly = max(0, monthly - f.sum) FROM (SELECT goal_id, sum(amount) AS sum FROM feed WHERE {theirs} GROUP BY goal_id) f WHERE f.goal_id = goal.id"),
        [account],
    )?;
    db.execute(&format!("DELETE FROM feed WHERE {theirs}"), [account])?;
    Ok(())
}

/// The key a booking has as a feed.
fn key(booking: &str) -> String {
    format!("{booking}.name || '|' || iif({booking}.route_from IS NULL, {booking}.account_id, {booking}.route_from || '>' || {booking}.route_to)")
}

pub fn is_feed(db: &Connection, booking: Id) -> Result<bool> {
    let sql = format!("SELECT EXISTS (SELECT 1 FROM booking b JOIN feed f ON f.key = {} WHERE b.id = ?)", key("b"));
    Ok(db.query_row(&sql, [booking], |r| r.get(0))?)
}

/// Lets the goals grow that a new booking feeds. `newest` is the last one that
/// was there before the statement it came with. An older one read in later does
/// not count, its money was there when the goal was set up.
pub fn feed(db: &Connection, booking: Id, newest: Id) -> Result {
    let sql = format!(
        "INSERT OR IGNORE INTO fed SELECT b.id, f.goal_id, f.amount FROM booking b JOIN feed f ON f.key = {}
         WHERE b.id = ?1 AND b.amount < 0
           AND NOT EXISTS (SELECT 1 FROM booking o WHERE coalesce(o.split_of, o.id) <> b.id AND o.id <= ?2 AND {} = f.key AND o.amount < 0 AND o.day >= b.day)
         RETURNING amount, goal_id",
        key("b"),
        key("o")
    );
    let mut feed = db.prepare(&sql)?;
    let fed = feed.query_map([booking, newest], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(i64, Id)>>>()?;
    for (amount, goal) in fed {
        db.execute("UPDATE goal SET saved = saved + ? WHERE id = ?", params![amount, goal])?;
    }
    Ok(())
}

/// Undoes what a booking has added, before it is deleted or becomes another.
pub fn take_back(db: &Connection, booking: Id) -> Result {
    db.execute("UPDATE goal SET saved = max(0, saved - f.amount) FROM fed f WHERE f.goal_id = goal.id AND f.booking_id = ?", [booking])?;
    db.execute("DELETE FROM fed WHERE booking_id = ?", [booking])?;
    Ok(())
}

/// The feeds as they were before a change, each with its latest booking.
pub struct Before {
    newest: Id,
    feeds: Vec<(String, Option<Id>)>,
}

impl Before {
    pub fn of(db: &Connection) -> Result<Before> {
        let mut read = db.prepare(&format!(
            "SELECT key, (SELECT coalesce(b.split_of, b.id) FROM booking b WHERE {} = f.key AND b.amount < 0 ORDER BY b.day DESC, b.id DESC LIMIT 1) FROM (SELECT DISTINCT key FROM feed) f",
            key("b")
        ))?;
        let feeds = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(Before { newest: db.query_row("SELECT coalesce(max(id), 0) FROM booking", [], |r| r.get(0))?, feeds })
    }

    /// Says that one booking has taken the place of another.
    pub fn replaced(&mut self, booking: Id, by: Id) {
        for (_, last) in self.feeds.iter_mut().filter(|f| f.1 == Some(booking)) {
            *last = Some(by);
        }
    }

    /// Lets the feeds go on under the name and the accounts their bookings have
    /// by now, or a goal would stop growing without a word.
    pub fn follow(&self, db: &Connection) -> Result {
        for (was, last) in &self.feeds {
            let now = match last {
                Some(last) => renamed(db, was, *last)?.unwrap_or_else(|| was.clone()),
                None => was.clone(),
            };
            let now = self.successor(db, &now, *last)?.unwrap_or(now);
            if now != *was {
                db.execute("UPDATE OR REPLACE feed SET key = ? WHERE key = ?", [&now, was])?;
            }
        }
        Ok(())
    }

    /// Follows the feeds and lets the goals grow that the new bookings feed.
    pub fn grow(&self, db: &Connection, feeding: &[Id]) -> Result {
        self.follow(db)?;
        for booking in feeding {
            feed(db, *booking, self.newest)?;
        }
        Ok(())
    }

    /// The first new booking that goes on where a feed has stopped: the same
    /// payment under another name or with its target known, or a transfer of
    /// that name and amount that has moved away from an account nobody uses.
    fn successor(&self, db: &Connection, now: &str, last: Option<Id>) -> Result<Option<String>> {
        let (name, way) = now.rsplit_once('|').unwrap_or_default();
        let (from, to) = way.split_once('>').unwrap_or_default();
        let sql = format!(
            "SELECT {b} FROM booking b LEFT JOIN booking o ON o.id = ?1
             WHERE b.id > ?2 AND b.amount < 0 AND {b} NOT IN (SELECT key FROM feed)
               AND NOT EXISTS (SELECT 1 FROM booking x WHERE x.id > ?2 AND {x} = ?3)
               AND (b.account_id = o.account_id AND b.amount = o.amount AND b.day > o.day
                    AND (b.iban = o.iban OR b.name = o.name AND (b.iban IS NULL OR o.iban IS NULL))
                    AND NOT EXISTS (SELECT 1 FROM booking x WHERE x.id <= ?2 AND {x} = {b})
                 OR b.name = ?4 AND b.route_to = CAST(?5 AS INTEGER) AND (o.id IS NULL OR b.amount = o.amount)
                    AND NOT EXISTS (SELECT 1 FROM account WHERE id = CAST(?6 AS INTEGER) AND NOT archived))
             ORDER BY b.day, b.id LIMIT 1",
            b = key("b"),
            x = key("x")
        );
        Ok(db.query_row(&sql, params![last, self.newest, now, name, to, from], |r| r.get(0)).optional()?)
    }
}

/// What a feed is called after its latest booking. A bank that has sent the old
/// name within the last weeks has matched some other payment to that booking.
fn renamed(db: &Connection, was: &str, last: Id) -> Result<Option<String>> {
    let sql = format!(
        "SELECT {} FROM booking b WHERE b.id = ?1 AND (b.name = ?3 OR NOT EXISTS (
             SELECT 1 FROM booking x WHERE {} = ?2 AND NOT x.own AND x.source IS b.source AND x.day >= date(b.day, '-41 days')))",
        key("b"),
        key("x")
    );
    let name = was.rsplit_once('|').map(|(name, _)| name);
    Ok(db.query_row(&sql, params![last, was, name], |r| r.get(0)).optional()?)
}

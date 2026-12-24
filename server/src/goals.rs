use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::accounts;
use crate::error::{Error, Result};
use crate::ids::Id;

/// Money put aside for something, as a part of what lies on an account.
#[derive(Serialize, Deserialize)]
pub struct Goal {
    id: Option<Id>,
    name: String,
    art: String,
    target: i64,
    #[serde(skip_deserializing)]
    saved: i64,
    monthly: i64,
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
    let mut feeds = db.prepare("SELECT key, amount FROM feed WHERE goal_id = ?")?;
    let mut read = db.prepare("SELECT id, name, art, target, saved, monthly, account_id FROM goal WHERE account_id IN temp.visible ORDER BY id")?;
    let list = read.query_map([], |r| {
        let id: Id = r.get(0)?;
        let feeds = feeds.query_map([id], |f| Ok(Feed { key: f.get(0)?, amount: f.get(1)? }))?.collect::<rusqlite::Result<_>>()?;
        Ok(Goal { id: Some(id), name: r.get(1)?, art: r.get(2)?, target: r.get(3)?, saved: r.get(4)?, monthly: r.get(5)?, account: r.get(6)?, feeds })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

fn must_see(db: &Connection, id: Id) -> Result {
    accounts::must_see(db, db.query_row("SELECT account_id FROM goal WHERE id = ?", [id], |r| r.get(0))?)
}

pub fn put(db: &Connection, goal: Goal) -> Result<Id> {
    accounts::must_see(db, goal.account)?;
    if goal.name.trim().is_empty() {
        return Err(Error::Invalid("name_missing"));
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
    db.execute(
        "UPDATE goal SET account_id = ?, name = ?, art = ?, target = ?, monthly = ? WHERE id = ?",
        params![goal.account, goal.name.trim(), goal.art, goal.target, goal.monthly, id],
    )?;
    db.execute("DELETE FROM feed WHERE goal_id = ?", [id])?;
    for feed in goal.feeds {
        db.execute("INSERT INTO feed VALUES (?, ?, ?)", params![id, feed.key, feed.amount])?;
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

/// Lets the goals grow that a new booking feeds. An older statement read in
/// later does not count, its money was there when the goal was set up.
pub fn feed(db: &Connection, booking: Id) -> Result {
    db.execute(
        "UPDATE goal SET saved = saved + f.amount
         FROM feed f JOIN booking b ON b.id = ?1 AND b.amount < 0
              AND f.key = b.name || '|' || iif(b.route_from IS NULL, b.account_id, b.route_from || '>' || b.route_to)
         WHERE f.goal_id = goal.id
           AND NOT EXISTS (SELECT 1 FROM booking o WHERE o.id <> b.id AND o.name = b.name AND o.account_id = b.account_id AND o.amount < 0 AND o.day >= b.day)",
        [booking],
    )?;
    Ok(())
}

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::bookings::NAMER;
use crate::calendar::{days_later, month, months_later};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::{accounts, limits, people};

/// Whether a row of `goal` is there for whoever is asking.
const MINE: &str = "(person_id = (SELECT person_id FROM temp.me) AND NOT EXISTS (SELECT 1 FROM temp.withheld w WHERE w.account_id = goal.account_id)
    OR person_id IS NULL AND account_id IN temp.visible)";
/// How long a feed counts after its last booking: a month, and some days for a
/// debit that comes late.
const OVERDUE: i32 = 41;
/// How far ahead the month is told in which a goal is reached.
const CENTURY: i64 = 1200;
/// How many goals one person can add. Their parts in those of others do not count.
const MOST: i64 = 200;
/// How many bookings can feed one goal, and how long one of their keys can be:
/// a payee and two accounts.
const MOST_FEEDS: i64 = 100;
const LONGEST_KEY: usize = limits::LONGEST_PAYEE + 50;

/// Money put aside for something, as a part of what lies on an account. In one
/// that several people save for, everything beside `joint` is about the part of
/// whoever is asking.
#[derive(Serialize, Deserialize)]
pub struct Goal {
    id: Option<Id>,
    pub name: String,
    art: String,
    pub target: i64,
    #[serde(skip_deserializing)]
    pub saved: i64,
    pub monthly: i64,
    /// Only a part in a common goal can do without one.
    account: Option<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    feeds: Vec<Feed>,
    /// Who saves for a new one too.
    #[serde(default, skip_serializing)]
    pub shared: Vec<Id>,
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub joint: Option<Joint>,
}

/// A recurring booking that adds to a goal by itself. Its key is the name and
/// the account, or for a transfer the name and both accounts.
#[derive(Serialize, Deserialize)]
struct Feed {
    key: String,
    amount: i64,
}

/// What everybody in a common goal learns of the others.
#[derive(Serialize)]
pub struct Joint {
    /// Whoever shares it.
    pub owner: Id,
    people: Vec<Saver>,
    /// The month it is reached in.
    end: Option<String>,
}

#[derive(Serialize)]
struct Saver {
    person: Id,
    saved: i64,
    /// When something was last put in.
    #[serde(skip_serializing_if = "Option::is_none")]
    day: Option<String>,
}

pub fn list(db: &Connection, today: Date) -> Result<Vec<Goal>> {
    let mut read = db.prepare(&format!(
        "SELECT id, name, art, target, saved, monthly, iif(account_id IN temp.visible, account_id, NULL), joint_id FROM goal WHERE {MINE} ORDER BY id"
    ))?;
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
            shared: vec![],
            joint: r.get::<_, Option<Id>>(7)?.map(|id| joint(db, id, today)).transpose()?,
        });
    }
    Ok(list)
}

fn joint(db: &Connection, id: Id, today: Date) -> Result<Joint> {
    let owner = db.query_row("SELECT person_id FROM goal WHERE id = ?", [id], |r| r.get(0))?;
    let mut read = db.prepare("SELECT person_id, saved, iif(saved > 0, paid, NULL) FROM goal WHERE joint_id = ? ORDER BY id")?;
    let people = read.query_map([id], |r| Ok(Saver { person: r.get(0)?, saved: r.get(1)?, day: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?;
    let sql = format!(
        "WITH paid AS MATERIALIZED (SELECT DISTINCT {} AS key FROM booking b WHERE b.day >= ?2 AND b.amount < 0)
         SELECT max(target) - sum(saved), sum(monthly - (
             SELECT coalesce(sum(f.amount), 0) FROM feed f WHERE f.goal_id = goal.id AND f.key NOT IN (SELECT key FROM paid)))
         FROM goal WHERE joint_id = ?1",
        key("b")
    );
    let (missing, monthly): (i64, i64) = db.query_row(&sql, params![id, days_later(today, -OVERDUE)], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let months = (missing > 0 && monthly > 0).then(|| (missing + monthly - 1) / monthly).filter(|m| *m <= CENTURY);
    Ok(Joint { owner, people, end: months.map(|m| month(months_later(today.first_of_month(), m as i32))) })
}

/// What feeds a goal, as far as one sees the accounts it comes from, and the
/// sum of the rest.
fn feeds(db: &Connection, goal: Id) -> Result<(Vec<Feed>, i64)> {
    let person = db.query_row("SELECT coalesce(person_id, (SELECT holder FROM account WHERE id = account_id)) FROM goal WHERE id = ?", [goal], |r| r.get(0))?;
    let mut read = db.prepare("SELECT key, amount FROM feed WHERE goal_id = ?")?;
    let mut rows = read.query([goal])?;
    let (mut feeds, mut hidden) = (vec![], 0);
    while let Some(r) = rows.next()? {
        let feed = Feed { key: r.get(0)?, amount: r.get(1)? };
        if feed.is_seen(db, person)? {
            feeds.push(feed);
        } else {
            hidden += feed.amount;
        }
    }
    Ok((feeds, hidden))
}

impl Feed {
    fn accounts(&self) -> impl Iterator<Item = &str> {
        self.key.rsplit_once('|').map_or("", |(_, accounts)| accounts).split('>')
    }

    /// `person` is whoever the goal belongs to, None for a feed that is new to it.
    fn is_seen(&self, db: &Connection, person: Option<Id>) -> Result<bool> {
        // One that was deleted has only been left in the goals of whoever held it.
        let mut seen = db.prepare(
            "SELECT EXISTS (SELECT 1 FROM temp.visible WHERE account_id = CAST(?1 AS INTEGER)) OR NOT EXISTS (SELECT 1 FROM account WHERE id = CAST(?1 AS INTEGER))
                AND ?2 IS (SELECT person_id FROM temp.me)",
        )?;
        Ok(self.accounts().map(|a| seen.query_row(params![a, person], |r| r.get(0))).collect::<rusqlite::Result<Vec<bool>>>()?.into_iter().all(|s| s))
    }

    /// Whether this person sees the accounts it speaks of.
    fn is_in_reach(&self, db: &Connection, person: Id) -> Result<bool> {
        let mut seen = db.prepare("SELECT EXISTS (SELECT 1 FROM temp.reach WHERE account_id = CAST(? AS INTEGER) AND person_id = ?)")?;
        Ok(self.accounts().map(|a| seen.query_row(params![a, person], |r| r.get(0))).collect::<rusqlite::Result<Vec<bool>>>()?.into_iter().all(|s| s))
    }

    /// Whether the money comes from an account of this person.
    fn is_paid_by(&self, db: &Connection, person: Id) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM account WHERE id = CAST(? AS INTEGER) AND holder = ?)";
        Ok(db.query_row(sql, params![self.accounts().next(), person], |r| r.get(0))?)
    }
}

/// One's own goal, or one's part in a common one.
struct Part {
    account: Option<Id>,
    person: Option<Id>,
    joint: Option<Id>,
}

fn find(db: &Connection, id: Id) -> Result<Part> {
    let sql = format!("SELECT account_id, person_id, joint_id FROM goal WHERE id = ? AND {MINE}");
    Ok(db.query_row(&sql, [id], |r| Ok(Part { account: r.get(0)?, person: r.get(1)?, joint: r.get(2)? }))?)
}

/// Finds a goal for a change that is up to whoever shares it.
fn must_own(db: &Connection, id: Id) -> Result<Part> {
    let part = find(db, id)?;
    if part.joint.is_some_and(|joint| joint != id) { Err(Error::Invalid("goal_owner_only")) } else { Ok(part) }
}

fn me(db: &Connection) -> Result<Id> {
    Ok(db.query_row("SELECT person_id FROM temp.me", [], |r| r.get(0))?)
}

pub fn put(db: &Connection, goal: Goal) -> Result<Id> {
    if let Some(account) = goal.account {
        accounts::must_see(db, account)?;
    }
    let name = limits::name(&goal.name)?;
    if goal.target < 0 || goal.monthly < 0 || goal.feeds.iter().any(|f| f.amount < 0) {
        return Err(Error::Invalid("amount_negative"));
    }
    if goal.feeds.iter().any(|f| f.key.chars().count() > LONGEST_KEY) {
        return Err(Error::Invalid("text_too_long"));
    }
    let me = me(db)?;
    let id = match goal.id {
        Some(id) => id,
        None => {
            let person = (!goal.shared.is_empty()).then_some(me);
            let account = goal.account.ok_or(Error::Invalid("field_missing"))?;
            let full = "SELECT count(*) >= ? FROM goal WHERE made_by = ? AND coalesce(joint_id, id) = id";
            if db.query_row(full, params![MOST, me], |r| r.get(0))? {
                return Err(Error::Invalid("too_many"));
            }
            db.execute("INSERT INTO goal (account_id, person_id, made_by, name, art, target) VALUES (?, ?, ?, '', '', 0)", params![account, person, me])?;
            Id(db.last_insert_rowid())
        }
    };
    let part = find(db, id)?;
    if part.person.is_none() && goal.account.is_none() {
        return Err(Error::Invalid("field_missing"));
    }
    if let (None, Some(from)) = (part.person, part.account)
        && goal.account != part.account
    {
        accounts::must_hold(db, from)?;
    }
    let same = "SELECT (name, art, target) = (?, ?, ?) FROM goal WHERE id = ?";
    if !db.query_row(same, params![name, goal.art, goal.target, id], |r| r.get::<_, bool>(0))? {
        must_own(db, id)?;
    }
    let (known, mut hidden) = feeds(db, id)?;
    let sql = "SELECT n.holder FROM account n, account o WHERE n.id = ? AND o.id = ? AND n.holder <> o.holder";
    let heir: Option<Id> = if part.person.is_none() { db.query_row(sql, params![goal.account, part.account], |r| r.get(0)).optional()? } else { None };
    if heir.is_some() {
        // Whoever holds it from here on would find the bookings of others in them.
        db.execute("DELETE FROM feed WHERE goal_id = ?", [id])?;
        hidden = 0;
    }
    // The sum that was shown comes back with every change.
    db.execute(
        "UPDATE goal SET account_id = ?1, monthly = iif(?2 = max(0, monthly - ?3), monthly, ?2 + ?3) WHERE id = ?4",
        params![goal.account, goal.monthly, hidden, id],
    )?;
    db.execute("UPDATE goal SET name = ?1, art = ?2, target = ?3 WHERE ?4 IN (id, joint_id)", params![name, goal.art, goal.target, id])?;
    for feed in &known {
        db.execute("DELETE FROM feed WHERE goal_id = ? AND key = ?", params![id, feed.key])?;
    }
    for feed in goal.feeds {
        let fits = part.joint.is_none() || feed.is_paid_by(db, me)?;
        let person = known.iter().any(|k| k.key == feed.key).then_some(me);
        let told = heir.map_or(Ok(true), |heir| feed.is_in_reach(db, heir))?;
        if goal.account.is_some() && fits && told && feed.is_seen(db, person)? {
            db.execute("INSERT INTO feed VALUES (?, ?, ?)", params![id, feed.key, feed.amount])?;
        }
    }
    if db.query_row("SELECT count(*) > ? FROM feed WHERE goal_id = ?", params![MOST_FEEDS, id], |r| r.get(0))? {
        return Err(Error::Invalid("too_many"));
    }
    if goal.id.is_none() && !goal.shared.is_empty() {
        share(db, id, &goal.shared)?;
    }
    settle(db)?;
    Ok(id)
}

pub fn pay_in(db: &Connection, id: Id, amount: i64, today: Date) -> Result {
    find(db, id)?;
    db.execute("UPDATE goal SET saved = max(0, saved + ?1), paid = iif(?1 > 0, ?2, paid) WHERE id = ?3", params![amount, today, id])?;
    Ok(())
}

/// Deletes a goal. The others who have saved for it keep their parts.
pub fn remove(db: &Connection, id: Id) -> Result {
    must_own(db, id)?;
    for other in others(db, id)? {
        detach(db, other.0)?;
    }
    db.execute("DELETE FROM goal WHERE id = ?", [id])?;
    settle(db)
}

/// The parts of the others in a common goal and whose they are.
fn others(db: &Connection, joint: Id) -> Result<Vec<(Id, Id)>> {
    let mut read = db.prepare("SELECT id, person_id FROM goal WHERE joint_id = ?1 AND id <> ?1")?;
    Ok(read.query_map([joint], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
}

/// Has just these people save for a goal too.
pub fn share(db: &Connection, id: Id, with: &[Id]) -> Result {
    let part = must_own(db, id)?;
    if let (None, Some(account)) = (part.person, part.account) {
        accounts::must_hold(db, account)?;
    }
    people::must_be_others(db, with)?;
    db.execute("UPDATE goal SET person_id = (SELECT person_id FROM temp.me), joint_id = id WHERE id = ?", [id])?;
    let there = others(db, id)?;
    for (part, _) in there.iter().filter(|(_, person)| !with.contains(person)) {
        detach(db, *part)?;
    }
    for person in with.iter().filter(|person| there.iter().all(|(_, there)| there != *person)) {
        take_in(db, id, *person)?;
    }
    untie_unseen(db)?;
    settle(db)
}

/// Gives somebody a part, which begins with what their bookings have added.
fn take_in(db: &Connection, joint: Id, person: Id) -> Result {
    let sql = "INSERT OR IGNORE INTO goal (name, art, target, person_id, made_by, joint_id) SELECT name, art, target, ?1, ?1, id FROM goal WHERE id = ?2";
    if db.execute(sql, params![person, joint])? == 0 {
        return Ok(());
    }
    let part = Id(db.last_insert_rowid());
    let mut read = db.prepare("SELECT key, amount FROM feed WHERE goal_id = ?")?;
    let feeds = read.query_map([joint], |r| Ok(Feed { key: r.get(0)?, amount: r.get(1)? }))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut monthly = 0;
    for feed in feeds {
        if feed.is_paid_by(db, person)? {
            db.execute("UPDATE feed SET goal_id = ? WHERE goal_id = ? AND key = ?", params![part, joint, feed.key])?;
            monthly += feed.amount;
        }
    }
    let sql = "SELECT min(coalesce(sum(f.amount), 0), (SELECT saved FROM goal WHERE id = ?1)), max(b.day)
               FROM fed f JOIN booking b ON b.id = f.booking_id JOIN account a ON a.id = b.account_id WHERE f.goal_id = ?1 AND a.holder = ?2";
    let (saved, paid): (i64, Option<String>) = db.query_row(sql, [joint, person], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if monthly == 0 && saved == 0 {
        return Ok(());
    }
    let sql = "UPDATE fed SET goal_id = ?1 WHERE goal_id = ?2 AND booking_id IN (SELECT b.id FROM booking b JOIN account a ON a.id = b.account_id WHERE a.holder = ?3)";
    db.execute(sql, [part, joint, person])?;
    db.execute("UPDATE goal SET saved = saved - ?, monthly = max(0, monthly - ?) WHERE id = ?", params![saved, monthly, joint])?;
    let sql = "UPDATE goal SET (account_id, saved, monthly, paid) = (SELECT account_id, ?1, ?2, ?3 FROM goal WHERE id = ?4) WHERE id = ?5";
    db.execute(sql, params![saved, monthly, paid, joint, part])?;
    Ok(())
}

/// Takes oneself out of a goal that somebody else shares.
pub fn leave(db: &Connection, id: Id) -> Result {
    if find(db, id)?.joint.is_none_or(|joint| joint == id) {
        return Err(Error::NotFound);
    }
    detach(db, id)?;
    settle(db)
}

/// Takes a part out of its common goal. It goes on as a goal of its person,
/// unless there is nothing in it.
fn detach(db: &Connection, part: Id) -> Result {
    db.execute("DELETE FROM goal WHERE id = ?1 AND saved = 0 AND monthly = 0 AND NOT EXISTS (SELECT 1 FROM feed WHERE goal_id = ?1)", [part])?;
    db.execute("UPDATE goal SET joint_id = NULL WHERE id = ?", [part])?;
    Ok(())
}

/// Lets goals be ordinary ones that nobody else saves for any more, once they
/// lie on an account of their person.
fn settle(db: &Connection) -> Result {
    db.execute("UPDATE goal SET joint_id = NULL WHERE joint_id = id AND NOT EXISTS (SELECT 1 FROM goal o WHERE o.joint_id = goal.id AND o.id <> goal.id)", [])?;
    db.execute("UPDATE goal SET person_id = NULL WHERE joint_id IS NULL AND person_id = (SELECT holder FROM account WHERE id = account_id)", [])?;
    Ok(())
}

/// Keeps the parts that lie on an account which is about to go.
pub fn untie_from(db: &Connection, account: Id) -> Result {
    untie(db, &format!("account_id = {account}"))
}

/// Keeps the parts on accounts that their people do not see any more.
pub fn untie_unseen(db: &Connection) -> Result {
    untie(db, "account_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM temp.reach r WHERE r.person_id = goal.person_id AND r.account_id = goal.account_id)")
}

fn untie(db: &Connection, which: &str) -> Result {
    db.execute(
        &format!(
            "UPDATE goal SET account_id = NULL, monthly = max(0, monthly - (SELECT coalesce(sum(amount), 0) FROM feed WHERE goal_id = goal.id))
             WHERE person_id IS NOT NULL AND {which}"
        ),
        [],
    )?;
    db.execute("DELETE FROM feed WHERE goal_id IN (SELECT id FROM goal WHERE account_id IS NULL)", [])?;
    Ok(())
}

/// Takes somebody who goes out of every common goal. One they share goes on
/// with whoever has been in it the longest, if possible somebody who has joined.
pub fn leave_all(db: &Connection, person: Id) -> Result {
    let mut read = db.prepare(
        "SELECT id, (SELECT o.id FROM goal o JOIN person p ON p.id = o.person_id WHERE o.joint_id = goal.id AND o.id <> goal.id
                     ORDER BY p.owner OR p.password IS NOT NULL DESC, o.id LIMIT 1)
         FROM goal WHERE joint_id = id AND person_id = ?",
    )?;
    let shared = read.query_map([person], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(Id, Id)>>>()?;
    for (joint, next) in shared {
        db.execute("UPDATE goal SET joint_id = ? WHERE joint_id = ?", [next, joint])?;
    }
    db.execute("DELETE FROM goal WHERE person_id = ?", [person])?;
    settle(db)
}

/// Leaves somebody only in these common goals, a list in JSON.
pub fn keep_only(db: &Connection, handle: &[u8], joint: &str) -> Result {
    let mut read = db.prepare(
        "SELECT id FROM goal WHERE person_id = (SELECT id FROM person WHERE handle = ?) AND joint_id <> id AND joint_id NOT IN (SELECT value FROM json_each(?))",
    )?;
    for part in read.query_map(params![handle, joint], |r| r.get(0))?.collect::<rusqlite::Result<Vec<Id>>>()? {
        detach(db, part)?;
    }
    settle(db)
}

/// Ends what an account that is about to go has added to the goals of others, who
/// would find its bookings named there.
pub fn forget_feeds(db: &Connection, account: Id) -> Result {
    let others = "SELECT json_group_array(id) FROM person WHERE id <> (SELECT holder FROM account WHERE id = ?)";
    forget_feeds_of(db, account, &db.query_row(others, [account], |r| r.get::<_, String>(0))?)
}

/// Ends what an account has added to the goals of these people, a list in JSON.
pub fn forget_feeds_of(db: &Connection, account: Id, people: &str) -> Result {
    let theirs =
        "goal_id IN (SELECT g.id FROM goal g JOIN account a ON a.id = g.account_id WHERE coalesce(g.person_id, a.holder) IN (SELECT value FROM json_each(?2)))
                  AND (key LIKE '%|' || ?1 OR key LIKE '%|' || ?1 || '>%' OR key LIKE '%>' || ?1)";
    db.execute(
        &format!("UPDATE goal SET monthly = max(0, monthly - f.sum) FROM (SELECT goal_id, sum(amount) AS sum FROM feed WHERE {theirs} GROUP BY goal_id) f WHERE f.goal_id = goal.id"),
        params![account, people],
    )?;
    db.execute(&format!("DELETE FROM feed WHERE {theirs}"), params![account, people])?;
    db.execute(
        "DELETE FROM fed WHERE booking_id IN (SELECT id FROM booking WHERE account_id = ?1)
            AND goal_id IN (SELECT g.id FROM goal g JOIN account a ON a.id = g.account_id WHERE coalesce(g.person_id, a.holder) IN (SELECT value FROM json_each(?2)))",
        params![account, people],
    )?;
    Ok(())
}

/// The key a booking has as a feed.
fn key(booking: &str) -> String {
    format!("{booking}.name || '|' || iif({booking}.route_from IS NULL, {booking}.account_id, {booking}.route_from || '>' || {booking}.route_to)")
}

/// Whether a goal `g` listens to a booking `b`: to those that come from whoever
/// holds the account it chose, and to others only from people who see it. Nothing
/// comes from an account that nobody sees who also sees the goal.
fn listens() -> String {
    let sees = |person: &str| {
        format!("iif(g.person_id IS NULL, g.account_id IN (SELECT account_id FROM temp.reach WHERE person_id = {person}), g.person_id = {person})")
    };
    format!(
        "EXISTS (SELECT 1 FROM temp.reach r WHERE r.account_id = b.account_id AND {}) AND ({NAMER} = (SELECT holder FROM account WHERE id = b.account_id) OR {})",
        sees("r.person_id"),
        sees(NAMER)
    )
}

pub fn is_feed(db: &Connection, booking: Id) -> Result<bool> {
    let sql =
        format!("SELECT EXISTS (SELECT 1 FROM booking b JOIN feed f ON f.key = {} JOIN goal g ON g.id = f.goal_id WHERE b.id = ? AND {})", key("b"), listens());
    Ok(db.query_row(&sql, [booking], |r| r.get(0))?)
}

/// Lets the goals grow that a new booking feeds. `newest` is the last one that
/// was there before the statement it came with. An older one read in later does
/// not count, its money was there when the goal was set up.
pub fn feed(db: &Connection, booking: Id, newest: Id) -> Result {
    let sql = format!(
        "INSERT OR IGNORE INTO fed SELECT b.id, f.goal_id, f.amount FROM booking b JOIN feed f ON f.key = {} JOIN goal g ON g.id = f.goal_id
         WHERE b.id = ?1 AND b.amount < 0 AND {}
           AND NOT EXISTS (SELECT 1 FROM booking o WHERE coalesce(o.split_of, o.id) <> b.id AND o.id <= ?2 AND {} = f.key AND o.amount < 0 AND o.day >= b.day)
         RETURNING amount, goal_id",
        key("b"),
        listens(),
        key("o")
    );
    let mut feed = db.prepare(&sql)?;
    let fed = feed.query_map([booking, newest], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(i64, Id)>>>()?;
    for (amount, goal) in fed {
        db.execute(
            "UPDATE goal SET saved = min(?4, saved + ?1), paid = max(coalesce(paid, ''), b.day) FROM booking b WHERE goal.id = ?2 AND b.id = ?3",
            params![amount, goal, booking, limits::LARGEST],
        )?;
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
            // The name alone has an index, and it is what stands before the last bar.
            "SELECT key, (SELECT coalesce(b.split_of, b.id) FROM booking b
                          WHERE b.name = substr(f.key, 1, length(rtrim(f.key, '0123456789>')) - 1) AND {} = f.key AND b.amount < 0 ORDER BY b.day DESC, b.id DESC LIMIT 1) FROM (SELECT DISTINCT key FROM feed) f",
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

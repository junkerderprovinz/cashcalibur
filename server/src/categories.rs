use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::ids::Id;
use crate::intake;
use crate::ki::look;
use crate::places::{self, Place};
use crate::sorting::{Sorter, learn};

/// Income, savings and moves always stand behind the others.
const BEHIND: i64 = 1000;

#[derive(Serialize, Deserialize)]
pub struct Category {
    #[serde(skip_deserializing)]
    id: Option<Id>,
    name: String,
    art: Option<String>,
    /// A place in the palette or a colour as a hex.
    hue: Value,
    limit: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(default)]
    words: String,
    subs: Vec<Sub>,
}

#[derive(Serialize, Deserialize)]
struct Sub {
    name: String,
    art: Option<String>,
    /// What it was called before, for one that is not new.
    #[serde(skip_serializing)]
    was: Option<String>,
}

pub fn list(db: &Connection) -> Result<Vec<Category>> {
    let mut subs = db.prepare("SELECT name, art FROM category WHERE parent_id = ? ORDER BY position, id")?;
    let mut read = db.prepare("SELECT id, name, art, hue, monthly_limit, kind, words FROM category WHERE parent_id IS NULL ORDER BY position, id")?;
    let list = read.query_map([], |r| {
        let subs = subs.query_map([r.get::<_, i64>(0)?], |s| Ok(Sub { name: s.get(0)?, art: s.get(1)?, was: None }))?;
        let hue: String = r.get(3)?;
        Ok(Category {
            id: r.get(0)?,
            name: r.get(1)?,
            art: r.get(2)?,
            hue: hue.parse::<i64>().map_or(Value::String(hue), Value::from),
            limit: r.get(4)?,
            kind: r.get(5)?,
            words: r.get(6)?,
            subs: subs.collect::<rusqlite::Result<_>>()?,
        })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Lays down the first categories, which only works once, and sorts what a
/// bank has sent before them.
pub fn start(db: &Connection, list: Vec<Category>) -> Result {
    if db.query_row("SELECT EXISTS (SELECT 1 FROM category)", [], |r| r.get(0))? {
        return Err(Error::Invalid("already_started"));
    }
    for (i, category) in (0i64..).zip(list) {
        let behind = if category.kind.is_some() { BEHIND } else { 0 };
        insert(db, category, behind + i)?;
    }
    intake::sort(db)
}

/// Takes further ones along and skips those there are.
pub fn add(db: &Connection, list: Vec<Category>) -> Result {
    for category in list {
        if places::top(db, &category.name)?.is_none() {
            let position = last(db)? + 1;
            insert(db, Category { kind: None, ..category }, position)?;
        }
    }
    Ok(())
}

fn last(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT coalesce(max(position), 0) FROM category WHERE parent_id IS NULL AND kind IS NULL", [], |r| r.get(0))?)
}

fn insert(db: &Connection, new: Category, position: i64) -> Result<i64> {
    db.execute(
        "INSERT INTO category (name, art, hue, monthly_limit, kind, words, position) VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![new.name.trim(), new.art, shade(&new.hue), new.limit, new.kind, new.words, position],
    )?;
    let id = db.last_insert_rowid();
    for (i, sub) in (0i64..).zip(new.subs) {
        insert_sub(db, id, new.kind.as_deref(), &sub, i)?;
    }
    Ok(id)
}

fn insert_sub(db: &Connection, parent: i64, kind: Option<&str>, sub: &Sub, position: i64) -> Result {
    let sql = "INSERT INTO category (parent_id, kind, name, art, position) VALUES (?, ?, ?, ?, ?)";
    db.execute(sql, params![parent, kind, sub.name.trim(), sub.art, position])?;
    Ok(())
}

fn shade(hue: &Value) -> String {
    hue.as_str().map_or_else(|| hue.to_string(), str::to_owned)
}

/// Bookings of one name that fit a category better than where they are.
#[derive(Serialize, Deserialize)]
pub struct Hit {
    pub name: String,
    #[serde(flatten)]
    pub place: Place,
    #[serde(default)]
    pub count: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// Saves a category and says which bookings fit it since.
pub fn put(db: &Connection, was: Option<&str>, new: Category, dropped: &[String]) -> Result<Vec<Hit>> {
    let old = was.map(|was| places::top(db, was)?.ok_or(Error::NotFound)).transpose()?;
    if new.name.trim().is_empty() || new.subs.iter().any(|s| s.name.trim().is_empty()) {
        return Err(Error::Invalid("name_missing"));
    }
    if places::top(db, &new.name)?.is_some_and(|id| Some(id) != old) {
        return Err(Error::Invalid("name_taken"));
    }
    let before = Sorter::new(db)?;
    let id = match old {
        Some(id) => {
            update(db, id, &new, dropped)?;
            id
        }
        None => {
            let position = last(db)? + 1;
            insert(db, Category { kind: None, ..new }, position)?
        }
    };
    let twice = "SELECT count(*) > count(DISTINCT fold(name)) FROM category WHERE parent_id = ?";
    if db.query_row(twice, [id], |r| r.get(0))? {
        return Err(Error::Invalid("subcategory_twice"));
    }
    look::open_again(db)?;
    fitting(db, id, &before)
}

fn update(db: &Connection, id: i64, new: &Category, dropped: &[String]) -> Result {
    db.execute(
        "UPDATE category SET name = ?, art = ?, hue = ?, monthly_limit = ?, words = ? WHERE id = ?",
        params![new.name.trim(), new.art, shade(&new.hue), new.limit, new.words, id],
    )?;
    let kind: Option<String> = db.query_row("SELECT kind FROM category WHERE id = ?", [id], |r| r.get(0))?;
    for name in dropped {
        let Some(sub) = sub(db, id, name)? else { continue };
        must_see_all(db, sub)?;
        move_all(db, sub, Some(id))?;
        db.execute("DELETE FROM category WHERE id = ?", [sub])?;
    }
    // Another device may have added some since, which come after these.
    db.execute("UPDATE category SET position = position + ? WHERE parent_id = ?", params![new.subs.len() as i64, id])?;
    let known = new.subs.iter().map(|s| s.was.as_deref().map_or(Ok(None), |was| sub(db, id, was))).collect::<Result<Vec<_>>>()?;
    for (i, (part, known)) in (0i64..).zip(new.subs.iter().zip(known)) {
        match known {
            Some(known) => {
                db.execute("UPDATE category SET name = ?, art = ?, position = ? WHERE id = ?", params![part.name.trim(), part.art, i, known])?;
            }
            // Renamed or deleted on another device.
            None if part.was.as_ref() == Some(&part.name) => {}
            None => insert_sub(db, id, kind.as_deref(), part, i)?,
        }
    }
    Ok(())
}

fn sub(db: &Connection, category: i64, name: &str) -> Result<Option<i64>> {
    let sql = "SELECT id FROM category WHERE parent_id = ? AND fold(name) = fold(?)";
    Ok(db.query_row(sql, params![category, name], |r| r.get(0)).optional()?)
}

/// Somebody invited cannot move what they do not see.
fn must_see_all(db: &Connection, category: i64) -> Result {
    let sql = "WITH family AS (SELECT id FROM category WHERE id = ?1 OR parent_id = ?1)
               SELECT EXISTS (SELECT 1 FROM booking WHERE category_id IN family AND account_id NOT IN temp.visible)
                   OR EXISTS (SELECT 1 FROM contract WHERE category_id IN family AND id NOT IN (SELECT id FROM temp.seen_contract))
                   OR EXISTS (SELECT 1 FROM rule WHERE category_id IN family AND id NOT IN (SELECT id FROM temp.seen_rule))";
    if db.query_row(sql, [category], |r| r.get(0))? { Err(Error::OwnerOnly) } else { Ok(()) }
}

/// Moves what counts in one category to another.
fn move_all(db: &Connection, from: i64, to: Option<i64>) -> Result {
    for table in ["booking", "contract"] {
        db.execute(&format!("UPDATE {table} SET category_id = ? WHERE category_id = ?"), params![to, from])?;
    }
    if to.is_some() {
        db.execute("UPDATE booking SET idea_id = ? WHERE idea_id = ?", params![to, from])?;
        db.execute("UPDATE rule SET category_id = ? WHERE category_id = ?", params![to, from])?;
    }
    Ok(())
}

fn fitting(db: &Connection, category: i64, before: &Sorter) -> Result<Vec<Hit>> {
    let after = Sorter::new(db)?;
    let mut names = db.prepare(
        "SELECT DISTINCT b.name FROM temp.seen_booking b LEFT JOIN category c ON c.id = b.category_id
         WHERE b.amount < 0 AND b.contract_id IS NULL AND b.route_from IS NULL AND NOT b.fix AND (c.kind IS NULL OR c.kind = 'save') ORDER BY b.name",
    )?;
    let mut elsewhere = db.prepare(
        "SELECT count(*), (SELECT c.name FROM temp.seen_booking x JOIN category c ON c.id = x.category_id WHERE x.name = ?1 AND x.category_id <> ?2 AND x.route_from IS NULL ORDER BY x.day DESC LIMIT 1)
         FROM temp.seen_booking WHERE name = ?1 AND category_id IS NOT ?2 AND route_from IS NULL AND NOT fix",
    )?;
    let mut hits = vec![];
    for name in names.query_map([], |r| r.get::<_, String>(0))? {
        let name = name?;
        let Some(place) = after.by_words(&name).filter(|p| before.by_words(&name) != Some(*p)) else { continue };
        if place != category && !db.query_row("SELECT parent_id IS ? FROM category WHERE id = ?", [category, place], |r| r.get(0))? {
            continue;
        }
        let (count, from) = elsewhere.query_row(params![name, place], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if count > 0 {
            hits.push(Hit { place: Place::of(db, place)?, name, count, from });
        }
    }
    Ok(hits)
}

pub fn sort_in(db: &Connection, hits: &[Hit]) -> Result {
    for hit in hits {
        let category = hit.place.id(db)?;
        let all = "UPDATE booking SET category_id = ? WHERE name = ? AND account_id IN temp.visible AND route_from IS NULL AND NOT fix";
        db.execute(all, params![category, hit.name])?;
        if db.query_row("SELECT EXISTS (SELECT 1 FROM rule_word WHERE key = fold(?))", [&hit.name], |r| r.get(0))? {
            learn(db, std::slice::from_ref(&hit.name), category, "du")?;
        }
    }
    Ok(())
}

/// Where the bookings of a deleted category go: to a place, or with a word to
/// wherever they would be sorted without it.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum To {
    Place(Place),
    Word(Word),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Word {
    Auto,
}

#[derive(Serialize, Default)]
pub struct Moved {
    all: usize,
    open: usize,
}

pub fn remove(db: &Connection, name: &str, to: Option<To>) -> Result<Moved> {
    let id = places::top(db, name)?.ok_or(Error::NotFound)?;
    if db.query_row("SELECT kind IS NOT NULL FROM category WHERE id = ?", [id], |r| r.get(0))? {
        return Err(Error::Invalid("category_fixed"));
    }
    must_see_all(db, id)?;
    let mut read = db.prepare("SELECT id FROM category WHERE id = ?1 OR parent_id = ?1")?;
    let family = read.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
    let mut read =
        db.prepare("SELECT id, name, purpose, amount FROM booking WHERE category_id IN (SELECT id FROM category WHERE id = ?1 OR parent_id = ?1)")?;
    let bookings =
        read.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<Vec<(i64, String, String, i64)>>>()?;
    let mut moved = Moved { all: bookings.len(), open: 0 };
    if let Some(To::Place(place)) = &to {
        let to = place.id(db)?;
        if family.contains(&to) {
            return Err(Error::Invalid("category_unknown"));
        }
        for member in family {
            move_all(db, member, Some(to))?;
        }
    }
    db.execute("DELETE FROM category WHERE id = ?", [id])?;
    match to {
        Some(To::Place(_)) => {}
        Some(To::Word(Word::Auto)) => {
            let sorter = Sorter::new(db)?;
            for (booking, name, purpose, amount) in bookings {
                let place = sorter.place(&name, &purpose, amount);
                db.execute("UPDATE booking SET category_id = ? WHERE id = ?", params![place, booking])?;
                moved.open += usize::from(place.is_none());
            }
        }
        None => moved.open = moved.all,
    }
    look::open_again(db)?;
    Ok(moved)
}

pub fn limit(db: &Connection, name: &str, limit: Option<i64>) -> Result {
    let id = places::top(db, name)?.ok_or(Error::NotFound)?;
    db.execute("UPDATE category SET monthly_limit = ? WHERE id = ?", params![limit, id])?;
    Ok(())
}

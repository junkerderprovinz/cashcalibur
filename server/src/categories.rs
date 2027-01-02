use std::collections::{BTreeMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::app::as_person;
use crate::auth::Who;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::ki::look;
use crate::places::{self, Place};
use crate::sorting::{Sorter, learn};
use crate::{intake, limits, tax};

/// Income, savings and moves always stand behind the others.
const BEHIND: i64 = 1000;
/// Subcategories included.
const MOST: i64 = 1000;
/// How many characters their words can have in all.
const MOST_WORDS: i64 = 100_000;

#[derive(Serialize, Deserialize)]
pub struct Category {
    #[serde(skip_deserializing)]
    id: Option<Id>,
    name: String,
    art: Option<String>,
    /// A place in the palette or a colour as a hex.
    hue: Value,
    limit: Option<i64>,
    /// Whether this person gathers it for their tax return. Left out by a
    /// client that does not know of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tax: Option<bool>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tax: Option<bool>,
    /// What it was called before, for one that is not new.
    #[serde(skip_serializing)]
    was: Option<String>,
}

pub fn list(db: &Connection) -> Result<Vec<Category>> {
    const TAX: &str = "(SELECT 1 FROM tax_category WHERE category_id = category.id AND person_id = (SELECT person_id FROM temp.me))";
    let mut subs = db.prepare(&format!("SELECT name, art, {TAX} FROM category WHERE parent_id = ? ORDER BY position, id"))?;
    let mut read = db.prepare(&format!(
        "SELECT id, name, art, hue, (SELECT amount FROM monthly_limit WHERE category_id = category.id AND person_id = (SELECT person_id FROM temp.me)),
                kind, words, {TAX} FROM category WHERE parent_id IS NULL ORDER BY position, id",
    ))?;
    let list = read.query_map([], |r| {
        let subs = subs.query_map([r.get::<_, i64>(0)?], |s| Ok(Sub { name: s.get(0)?, art: s.get(1)?, tax: s.get(2)?, was: None }))?;
        let hue: String = r.get(3)?;
        Ok(Category {
            id: r.get(0)?,
            name: r.get(1)?,
            art: r.get(2)?,
            hue: hue.parse::<i64>().map_or(Value::String(hue), Value::from),
            limit: r.get(4)?,
            kind: r.get(5)?,
            words: r.get(6)?,
            tax: r.get(7)?,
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
    must_be_few(db)?;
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
    must_be_few(db)
}

fn last(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT coalesce(max(position), 0) FROM category WHERE parent_id IS NULL AND kind IS NULL", [], |r| r.get(0))?)
}

fn insert(db: &Connection, new: Category, position: i64) -> Result<i64> {
    db.execute(
        "INSERT INTO category (name, art, hue, kind, words, position, made_by) VALUES (?, ?, ?, ?, ?, ?, (SELECT person_id FROM temp.me))",
        params![limits::name(&new.name)?, new.art, shade(&new.hue), new.kind, new.words, position],
    )?;
    let id = db.last_insert_rowid();
    set_limit(db, id, new.limit)?;
    tax::gather(db, id, new.tax)?;
    for (i, sub) in (0i64..).zip(new.subs) {
        insert_sub(db, id, new.kind.as_deref(), &sub, i)?;
    }
    Ok(id)
}

fn insert_sub(db: &Connection, parent: i64, kind: Option<&str>, sub: &Sub, position: i64) -> Result {
    let sql = "INSERT INTO category (parent_id, kind, name, art, position, made_by) VALUES (?, ?, ?, ?, ?, (SELECT person_id FROM temp.me))";
    db.execute(sql, params![parent, kind, limits::name(&sub.name)?, sub.art, position])?;
    tax::gather(db, db.last_insert_rowid(), sub.tax)
}

/// Every booking goes through all of them when it is sorted.
fn must_be_few(db: &Connection) -> Result {
    if db.query_row("SELECT count(*) > ? OR total(length(words)) > ? FROM category", [MOST, MOST_WORDS], |r| r.get(0))? {
        Err(Error::Invalid("too_many"))
    } else {
        Ok(())
    }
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
pub fn put(db: &Connection, who: &Who, was: Option<&str>, new: Category, dropped: &[String]) -> Result<Vec<Hit>> {
    let old = was.map(|was| places::top(db, was)?.ok_or(Error::NotFound)).transpose()?;
    if places::top(db, &new.name)?.is_some_and(|id| Some(id) != old) {
        return Err(Error::Invalid("name_taken"));
    }
    let before = Sorter::new(db)?;
    let said = old.map(|id| says(db, id)).transpose()?;
    let id = match old {
        Some(id) => {
            update(db, who, id, &new, dropped)?;
            id
        }
        None => {
            let position = last(db)? + 1;
            insert(db, Category { kind: None, ..new }, position)?
        }
    };
    must_be_few(db)?;
    let twice = "SELECT count(*) > count(DISTINCT fold(name)) FROM category WHERE parent_id = ?";
    if db.query_row(twice, [id], |r| r.get(0))? {
        return Err(Error::Invalid("subcategory_twice"));
    }
    if said != Some(says(db, id)?) {
        look::open_again(db)?;
    }
    fitting(db, id, &before)
}

/// The names and words of a category and those in it, by which it is chosen.
fn says(db: &Connection, category: i64) -> Result<Vec<(i64, String, String)>> {
    let mut read = db.prepare("SELECT id, name, words FROM category WHERE ?1 IN (id, parent_id) ORDER BY id")?;
    Ok(read.query_map([category], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)
}

fn update(db: &Connection, who: &Who, id: i64, new: &Category, dropped: &[String]) -> Result {
    let sql = "UPDATE category SET name = ?, art = ?, hue = ?, words = ? WHERE id = ?";
    db.execute(sql, params![limits::name(&new.name)?, new.art, shade(&new.hue), new.words, id])?;
    set_limit(db, id, new.limit)?;
    tax::gather(db, id, new.tax)?;
    let kind: Option<String> = db.query_row("SELECT kind FROM category WHERE id = ?", [id], |r| r.get(0))?;
    for name in dropped {
        let Some(sub) = sub(db, id, name)? else { continue };
        may_clear(db, who, sub)?;
        move_all(db, sub, Some(id))?;
        db.execute("DELETE FROM category WHERE id = ?", [sub])?;
    }
    // Another device may have added some since, which come after these.
    db.execute("UPDATE category SET position = position + ? WHERE parent_id = ?", params![new.subs.len() as i64, id])?;
    let known = new.subs.iter().map(|s| s.was.as_deref().map_or(Ok(None), |was| sub(db, id, was))).collect::<Result<Vec<_>>>()?;
    for (i, (part, known)) in (0i64..).zip(new.subs.iter().zip(known)) {
        match known {
            Some(known) => {
                let sql = "UPDATE category SET name = ?, art = ?, position = ? WHERE id = ?";
                db.execute(sql, params![limits::name(&part.name)?, part.art, i, known])?;
                tax::gather(db, known, part.tax)?;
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

/// Only the owner may clear away a category that hidden bookings are in, or that
/// others have a limit or a mark for their taxes on, or nobody could. In one
/// that this person has made, those do not count that only its words have
/// brought there, or a refusal would tell of a word that was guessed.
fn may_clear(db: &Connection, who: &Who, category: i64) -> Result {
    if who.owner {
        return Ok(());
    }
    let mut read = db.prepare("SELECT id, made_by IS ?2 FROM category WHERE id = ?1 OR parent_id = ?1")?;
    let family = read.query_map([category, who.person], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<BTreeMap<i64, bool>>>()?;
    let sorter = Sorter::new(db)?;
    let mut read = db.prepare("SELECT DISTINCT b.name FROM booking b WHERE b.category_id = ? AND b.account_id NOT IN temp.visible")?;
    for id in family.keys() {
        for name in read.query_map([id], |r| r.get::<_, String>(0))? {
            if family.values().any(|mine| !mine) || sorter.by_words(&name?).is_none_or(|place| !family.contains_key(&place)) {
                return Err(Error::OwnerOnly);
            }
        }
    }
    let sql = "WITH family AS (SELECT id FROM category WHERE id = ?1 OR parent_id = ?1)
               SELECT EXISTS (SELECT 1 FROM contract WHERE category_id IN family AND id NOT IN (SELECT id FROM temp.seen_contract))
                   OR EXISTS (SELECT 1 FROM rule JOIN rule_word w ON w.rule_id = rule.id
                              WHERE category_id IN family AND (w.rule_id, w.key) NOT IN (SELECT rule_id, key FROM temp.seen_word))
                   OR EXISTS (SELECT 1 FROM monthly_limit WHERE category_id IN family AND person_id <> ?2)
                   OR EXISTS (SELECT 1 FROM tax_category WHERE category_id IN family AND person_id <> ?2)";
    if db.query_row(sql, params![category, who.person], |r| r.get(0))? { Err(Error::OwnerOnly) } else { Ok(()) }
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
    let mut read = db.prepare("SELECT key FROM temp.seen_word")?;
    let known = read.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<HashSet<String>>>()?;
    let mut learned = BTreeMap::new();
    for hit in hits {
        let category = hit.place.id(db)?;
        let all = "UPDATE booking SET category_id = ? WHERE name = ? AND account_id IN temp.visible AND route_from IS NULL AND NOT fix";
        db.execute(all, params![category, hit.name])?;
        let key = hit.name.to_lowercase();
        if known.contains(&key) {
            learned.insert(key, (vec![hit.name.clone()], category));
        }
    }
    learn(db, &learned.into_values().collect::<Vec<_>>(), "du")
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

/// The bookings this person sees.
#[derive(Serialize, Default)]
pub struct Moved {
    all: usize,
    open: usize,
}

pub fn remove(db: &Connection, who: &Who, name: &str, to: Option<To>) -> Result<Moved> {
    let id = places::top(db, name)?.ok_or(Error::NotFound)?;
    if db.query_row("SELECT kind IS NOT NULL FROM category WHERE id = ?", [id], |r| r.get(0))? {
        return Err(Error::Invalid("category_fixed"));
    }
    may_clear(db, who, id)?;
    let mut read = db.prepare("SELECT id FROM category WHERE id = ?1 OR parent_id = ?1")?;
    let family = read.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
    let mut read = db.prepare(
        "SELECT b.id, b.name, b.purpose, b.amount, b.nameless, iif(b.account_id IN temp.visible, NULL, a.holder) FROM booking b JOIN account a ON a.id = b.account_id
         WHERE b.category_id IN (SELECT id FROM category WHERE id = ?1 OR parent_id = ?1)",
    )?;
    let list =
        read.query_map([id], |r| Ok((r.get(5)?, Loose { id: r.get(0)?, name: r.get(1)?, purpose: r.get(2)?, amount: r.get(3)?, nameless: r.get(4)? })))?;
    let mut hidden: BTreeMap<i64, Vec<Loose>> = BTreeMap::new();
    let mut seen = vec![];
    for booking in list.collect::<rusqlite::Result<Vec<(Option<i64>, Loose)>>>()? {
        match booking {
            (Some(holder), booking) => hidden.entry(holder).or_default().push(booking),
            (None, booking) => seen.push(booking),
        }
    }
    let mut moved = Moved { all: seen.len(), open: 0 };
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
    let auto = matches!(to, Some(To::Word(Word::Auto)));
    match to {
        Some(To::Place(_)) => {}
        Some(To::Word(Word::Auto)) => moved.open = sort_anew(db, &seen)?,
        None => moved.open = moved.all,
    }
    // Where the bookings of others go is not up to somebody who is a guest here.
    if auto || !who.owner {
        for (holder, bookings) in hidden {
            as_person(db, holder, || sort_anew(db, &bookings).map(|_| ()))?;
        }
    }
    look::open_again(db)?;
    Ok(moved)
}

struct Loose {
    id: i64,
    name: String,
    purpose: String,
    amount: i64,
    nameless: bool,
}

/// Returns how many of them fit nowhere.
fn sort_anew(db: &Connection, bookings: &[Loose]) -> Result<usize> {
    let sorter = Sorter::new(db)?;
    let mut open = 0;
    for b in bookings {
        let place = sorter.place(&b.name, &b.purpose, b.amount, b.nameless);
        db.execute("UPDATE booking SET category_id = ? WHERE id = ?", params![place, b.id])?;
        open += usize::from(place.is_none());
    }
    Ok(open)
}

pub fn limit(db: &Connection, name: &str, limit: Option<i64>) -> Result {
    set_limit(db, places::top(db, name)?.ok_or(Error::NotFound)?, limit)
}

fn set_limit(db: &Connection, category: i64, limit: Option<i64>) -> Result {
    match limit {
        Some(limit) => db.execute(
            "INSERT INTO monthly_limit SELECT person_id, ?, ? FROM temp.me WHERE true ON CONFLICT DO UPDATE SET amount = excluded.amount",
            [category, limit],
        )?,
        None => db.execute("DELETE FROM monthly_limit WHERE category_id = ? AND person_id = (SELECT person_id FROM temp.me)", [category])?,
    };
    Ok(())
}

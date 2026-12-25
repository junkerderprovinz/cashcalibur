use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::ids::Id;
use crate::places::Place;
use crate::sorting::{Sorter, holds, learn, teach};

/// Who fills in a category by itself: every booking that has `name` or one of
/// the words in `also` in its name.
#[derive(Serialize)]
pub struct Rule {
    id: Id,
    name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    also: Vec<String>,
    #[serde(flatten)]
    place: Place,
    by: String,
}

pub fn list(db: &Connection) -> Result<Vec<Rule>> {
    let mut words = db.prepare("SELECT word FROM rule_word WHERE rule_id = ? ORDER BY position")?;
    let mut read = db.prepare("SELECT id, category_id, by FROM temp.seen_rule")?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let mut words = words.query_map([r.get::<_, i64>(0)?], |w| w.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
        list.push(Rule { id: r.get(0)?, name: words.remove(0), also: words, place: Place::of(db, r.get(1)?)?, by: r.get(2)? });
    }
    list.sort_by_key(|r| r.name.to_lowercase());
    Ok(list)
}

/// Saves a rule and, with `old`, applies it to the bookings there are, except
/// those that a longer word sends elsewhere. Returns how many of them moved.
pub fn put(db: &Connection, words: &[String], place: &Place, old: bool, was: Option<&str>) -> Result<usize> {
    let words: Vec<String> = words.iter().map(|w| w.trim().to_owned()).filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    let category = place.id(db)?;
    match was {
        Some(was) => {
            let rule = find(db, was)?;
            db.execute("UPDATE rule SET category_id = ?, by = 'du', made_by = (SELECT person_id FROM temp.me) WHERE id = ?", params![category, rule])?;
            db.execute("DELETE FROM rule_word WHERE rule_id = ?", [rule])?;
            teach(db, rule, &words)?;
        }
        None => learn(db, &words, category, "du")?,
    }
    if !old {
        return Ok(0);
    }
    let keys: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let sorter = Sorter::new(db)?;
    let mut read = db.prepare(
        "SELECT id, fold(name) FROM temp.seen_booking
         WHERE category_id IS NOT ? AND contract_id IS NULL AND route_from IS NULL AND refund_of IS NULL AND NOT fix",
    )?;
    let elsewhere = read.query_map([category], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(Id, String)>>>()?;
    let mut moved = 0;
    for (id, name) in elsewhere {
        if keys.iter().any(|key| holds(&name, key)) && sorter.by_rule(&name) == Some(category) {
            moved += db.execute("UPDATE booking SET category_id = ? WHERE id = ?", params![category, id])?;
        }
    }
    Ok(moved)
}

fn find(db: &Connection, name: &str) -> Result<i64> {
    let sql = "SELECT rule_id FROM rule_word WHERE key = fold(?) AND rule_id IN (SELECT id FROM temp.seen_rule)";
    db.query_row(sql, [name], |r| r.get(0)).optional()?.ok_or(Error::NotFound)
}

pub fn remove(db: &Connection, name: &str) -> Result {
    db.execute("DELETE FROM rule WHERE id = ?", [find(db, name)?])?;
    Ok(())
}

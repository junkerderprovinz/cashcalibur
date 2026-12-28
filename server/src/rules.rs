use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::ids::Id;
use crate::limits;
use crate::places::Place;
use crate::sorting::{Sorter, empty, holds, learn, teach};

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
    let mut read = db.prepare("SELECT r.id, w.word, r.category_id, r.by FROM temp.seen_word w JOIN rule r ON r.id = w.rule_id ORDER BY w.position")?;
    let mut rows = read.query([])?;
    let mut rules: HashMap<Id, Rule> = HashMap::new();
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        match rules.get_mut(&id) {
            Some(rule) => rule.also.push(r.get(1)?),
            None => {
                rules.insert(id, Rule { id, name: r.get(1)?, also: vec![], place: Place::of(db, r.get(2)?)?, by: r.get(3)? });
            }
        }
    }
    let mut list: Vec<Rule> = rules.into_values().collect();
    list.sort_by_key(|r| (r.name.to_lowercase(), r.id));
    Ok(list)
}

/// Saves a rule and, with `old`, applies it to the bookings there are, except
/// those that a longer word sends elsewhere. Returns how many of them moved.
pub fn put(db: &Connection, words: &[String], place: &Place, old: bool, was: Option<&str>) -> Result<usize> {
    let words = limits::words(words)?;
    if words.is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    let category = place.id(db)?;
    let known = was.map(|was| find(db, was)).transpose()?;
    if let Some(rule) = known {
        let sql = "UPDATE rule SET category_id = ?, by = 'du', made_by = (SELECT person_id FROM temp.me), newest = (SELECT coalesce(max(id), 0) FROM booking)
                   WHERE id = ? AND NOT EXISTS (SELECT 1 FROM rule_word WHERE rule_id = rule.id AND (rule_id, key) NOT IN (SELECT rule_id, key FROM temp.seen_word))";
        if db.execute(sql, params![category, rule])? > 0 {
            db.execute("DELETE FROM rule_word WHERE rule_id = ?", [rule])?;
            teach(db, rule, &words)?;
        } else {
            empty(db, rule)?;
            learn(db, &[(words.clone(), category)], "du")?;
        }
    } else {
        learn(db, &[(words.clone(), category)], "du")?;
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
    let sql = "SELECT rule_id FROM temp.seen_word WHERE key = fold(?)";
    db.query_row(sql, [name], |r| r.get(0)).optional()?.ok_or(Error::NotFound)
}

pub fn remove(db: &Connection, name: &str) -> Result {
    empty(db, find(db, name)?)
}

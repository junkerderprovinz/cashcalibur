use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Value, json};

use super::plain::{DIGITS, Plain};
use crate::error::Result;
use crate::places::Place;

/// The categories money can be spent in, numbered for the model. It answers
/// with a number, so it can only pick one that is there.
pub struct Choices {
    list: Vec<Choice>,
    plain: Plain,
}

struct Choice {
    id: i64,
    place: Place,
    words: String,
}

#[derive(Serialize)]
struct Shown {
    number: usize,
    category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    sub: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    includes: String,
}

impl Choices {
    pub fn read(db: &Connection) -> Result<Choices> {
        let mut read = db.prepare(
            "SELECT c.id, coalesce(p.name, c.name), iif(p.id IS NULL, NULL, c.name), c.words
             FROM category c LEFT JOIN category p ON p.id = c.parent_id WHERE c.kind IS NULL OR c.kind = 'save'
             ORDER BY coalesce(p.position, c.position), coalesce(p.id, c.id), p.id IS NOT NULL, c.position, c.id",
        )?;
        let list = read.query_map([], |r| Ok(Choice { id: r.get(0)?, place: Place { category: r.get(1)?, sub: r.get(2)? }, words: r.get(3)? }))?;
        Ok(Choices { list: list.collect::<rusqlite::Result<_>>()?, plain: Plain::new(db)? })
    }

    pub fn shown(&self) -> Value {
        let plain = |text: &str| self.plain.text(text, DIGITS);
        let shown = |(number, c): (usize, &Choice)| Shown {
            number,
            category: plain(&c.place.category),
            sub: c.place.sub.as_deref().map(plain),
            includes: plain(&c.words),
        };
        json!((1..).zip(&self.list).map(shown).collect::<Vec<_>>())
    }

    fn get(&self, number: usize) -> Option<&Choice> {
        self.list.get(number.checked_sub(1)?)
    }

    pub fn id(&self, number: usize) -> Option<i64> {
        self.get(number).map(|c| c.id)
    }

    pub fn place(&self, number: usize) -> Option<Place> {
        self.get(number).map(|c| c.place.clone())
    }
}

/// A number from a list, or none.
pub fn number_or_null() -> Value {
    json!({ "type": ["integer", "null"] })
}

pub fn text_or_null() -> Value {
    json!({ "type": ["string", "null"] })
}

//! Clients name a category and its subcategory, the database keeps one number
//! for both.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
}

impl Place {
    pub fn id(&self, db: &Connection) -> Result<i64> {
        let top = top(db, &self.category)?.ok_or(Error::Invalid("category_unknown"))?;
        let Some(sub) = &self.sub else { return Ok(top) };
        let sql = "SELECT id FROM category WHERE parent_id = ? AND fold(name) = fold(?)";
        db.query_row(sql, (top, sub), |r| r.get(0)).optional()?.ok_or(Error::Invalid("category_unknown"))
    }

    pub fn of(db: &Connection, id: i64) -> Result<Place> {
        let sql = "SELECT coalesce(p.name, c.name), iif(p.id IS NULL, NULL, c.name) FROM category c LEFT JOIN category p ON p.id = c.parent_id WHERE c.id = ?";
        Ok(db.query_row(sql, [id], |r| Ok(Place { category: r.get(0)?, sub: r.get(1)? }))?)
    }

    pub fn written(&self) -> String {
        match &self.sub {
            Some(sub) => format!("{}, {sub}", self.category),
            None => self.category.clone(),
        }
    }
}

/// The place two optional fields name, as in a new booking.
pub fn optional(db: &Connection, category: Option<String>, sub: Option<String>) -> Result<Option<i64>> {
    category.map(|category| Place { category, sub }.id(db)).transpose()
}

pub fn top(db: &Connection, name: &str) -> Result<Option<i64>> {
    let sql = "SELECT id FROM category WHERE parent_id IS NULL AND fold(name) = fold(?)";
    Ok(db.query_row(sql, [name.trim()], |r| r.get(0)).optional()?)
}

/// The category for income, savings or moves between own accounts.
pub fn fixed(db: &Connection, kind: &str) -> Result<Option<i64>> {
    let sql = "SELECT id FROM category WHERE kind = ? AND parent_id IS NULL ORDER BY position LIMIT 1";
    Ok(db.query_row(sql, [kind], |r| r.get(0)).optional()?)
}

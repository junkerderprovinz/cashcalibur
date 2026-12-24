use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Result;

pub fn read<T: DeserializeOwned>(db: &Connection, key: &str) -> Result<Option<T>> {
    let text: Option<String> = db.query_row("SELECT value FROM setting WHERE key = ?", [key], |r| r.get(0)).optional()?;
    Ok(text.map(|t| serde_json::from_str(&t)).transpose()?)
}

pub fn write<T: Serialize>(db: &Connection, key: &str, value: &T) -> Result {
    db.execute("INSERT OR REPLACE INTO setting (key, value) VALUES (?, ?)", params![key, serde_json::to_string(value)?])?;
    Ok(())
}

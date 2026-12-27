//! SQLite files from other people's apps. Anybody may have made one up, so only
//! tables with nothing to run in them are read.

use rusqlite::config::DbConfig;
use rusqlite::{Connection, Row};

use crate::error::{Error, Result};
use crate::import::room::{MOST_ROWS, too_large};

pub const BEGINNING: &[u8] = b"SQLite format 3\0";

pub fn unknown<E>(_: E) -> Error {
    Error::Invalid("file_unknown")
}

/// Opens a copy in memory in which all of these tables are there and sound.
pub fn open(bytes: &[u8], tables: &[&str]) -> Result<Connection> {
    let db = opened(bytes).map_err(unknown)?;
    for table in tables {
        if !has(&db, table)? {
            return Err(unknown(()));
        }
    }
    Ok(db)
}

fn opened(bytes: &[u8]) -> rusqlite::Result<Connection> {
    let mut db = Connection::open_in_memory()?;
    for (config, on) in [
        (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
        (DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false),
    ] {
        db.set_db_config(config, on)?;
    }
    db.deserialize_read_exact("main", bytes, bytes.len(), true)?;
    // A constraint may hold an expression that takes forever.
    db.pragma_update(None, "ignore_check_constraints", true)?;
    Ok(db)
}

/// Says whether the table is there, and refuses a damaged one, whose rows may
/// never end.
pub fn has(db: &Connection, table: &str) -> Result<bool> {
    if !is_plain(db, table).map_err(unknown)? {
        return Ok(false);
    }
    let state: String = db.query_row(&format!("PRAGMA quick_check({table})"), [], |r| r.get(0)).map_err(unknown)?;
    if state == "ok" { Ok(true) } else { Err(unknown(())) }
}

fn is_plain(db: &Connection, table: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM pragma_table_list WHERE schema = 'main' AND name = ?1 AND type = 'table')
                  AND NOT EXISTS (SELECT 1 FROM pragma_table_xinfo(?1) WHERE hidden)";
    db.query_row(sql, [table], |r| r.get(0))
}

/// Reads as many rows as anybody may have.
pub fn all<T>(db: &Connection, sql: &str, read: impl FnMut(&Row) -> rusqlite::Result<T>) -> Result<Vec<T>> {
    let mut query = db.prepare(sql).map_err(unknown)?;
    let rows = query.query_map([], read).map_err(unknown)?.take(MOST_ROWS + 1).collect::<rusqlite::Result<Vec<T>>>().map_err(unknown)?;
    if rows.len() > MOST_ROWS { Err(too_large()) } else { Ok(rows) }
}

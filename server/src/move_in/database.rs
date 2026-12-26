//! SQLite files from other people's apps. Anybody may have made one up, so only
//! tables with nothing to run in them are read.

use rusqlite::config::DbConfig;
use rusqlite::{Connection, Row};

pub const BEGINNING: &[u8] = b"SQLite format 3\0";

/// Opens a copy in memory in which all of these tables are there and sound.
pub fn open(bytes: &[u8], tables: &[&str]) -> anyhow::Result<Connection> {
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
    for table in tables {
        anyhow::ensure!(is_plain(&db, table)?, "{table} is no plain table");
        let state: String = db.query_row(&format!("PRAGMA quick_check({table})"), [], |r| r.get(0))?;
        anyhow::ensure!(state == "ok", "{table} is damaged");
    }
    Ok(db)
}

pub fn is_plain(db: &Connection, table: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM pragma_table_list WHERE schema = 'main' AND name = ?1 AND type = 'table')
                  AND NOT EXISTS (SELECT 1 FROM pragma_table_xinfo(?1) WHERE hidden)";
    db.query_row(sql, [table], |r| r.get(0))
}

pub fn all<T>(db: &Connection, sql: &str, read: impl FnMut(&Row) -> rusqlite::Result<T>) -> rusqlite::Result<Vec<T>> {
    db.prepare(sql)?.query_map([], read)?.collect()
}

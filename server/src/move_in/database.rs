//! SQLite files from other people's apps. Anybody may have made one up, so only
//! tables with nothing to run in them are read.

use rusqlite::config::DbConfig;
use rusqlite::{Connection, Row};

use crate::error::{Error, Result};
use crate::import::room::{MOST_ROWS, too_large};

pub const BEGINNING: &[u8] = b"SQLite format 3\0";

/// A row that leaves a column out has its default, so a long one would be there
/// once for every row.
const LONGEST_DEFAULT: usize = 100;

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

/// Asks by the statements, since a file may have a table that is called like one
/// of the functions of the same name.
fn is_plain(db: &Connection, table: &str) -> rusqlite::Result<bool> {
    let mut plain = false;
    db.pragma(Some("main"), "table_list", table, |r| {
        plain |= r.get::<_, String>("schema")? == "main" && r.get::<_, String>("name")? == table && r.get::<_, String>("type")? == "table";
        Ok(())
    })?;
    db.pragma(Some("main"), "table_xinfo", table, |r| {
        let default = r.get::<_, Option<String>>("dflt_value")?.unwrap_or_default();
        plain &= r.get::<_, i64>("hidden")? == 0 && default.len() <= LONGEST_DEFAULT;
        Ok(())
    })?;
    Ok(plain)
}

pub fn has_column(db: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut found = false;
    let look = |r: &Row| {
        found |= r.get::<_, String>("name")? == column;
        Ok(())
    };
    db.pragma(Some("main"), "table_info", table, look).map_err(unknown)?;
    Ok(found)
}

/// Reads as many rows as anybody may have.
pub fn all<T>(db: &Connection, sql: &str, read: impl FnMut(&Row) -> rusqlite::Result<T>) -> Result<Vec<T>> {
    let mut query = db.prepare(sql).map_err(unknown)?;
    let rows = query.query_map([], read).map_err(unknown)?.take(MOST_ROWS + 1).collect::<rusqlite::Result<Vec<T>>>().map_err(unknown)?;
    if rows.len() > MOST_ROWS { Err(too_large()) } else { Ok(rows) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_refused(sql: &str) -> bool {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(sql).unwrap();
        let bytes = db.serialize("main").unwrap().to_vec();
        matches!(open(&bytes, &["bookings"]), Err(Error::Invalid("file_unknown")))
    }

    #[test]
    fn a_table_with_more_rows_than_anybody_has_is_too_large() {
        let count = |rows: usize| {
            let sql = format!("WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n LIMIT {rows}) SELECT i FROM n");
            all(&Connection::open_in_memory().unwrap(), &sql, |r| r.get::<_, i64>(0)).map(|list| list.len())
        };
        assert_eq!(count(MOST_ROWS).unwrap(), MOST_ROWS);
        assert!(matches!(count(MOST_ROWS + 1), Err(Error::Invalid("file_too_large"))));
    }

    #[test]
    fn a_file_cannot_vouch_for_its_own_tables() {
        assert!(!is_refused("CREATE TABLE bookings (id TEXT, name TEXT DEFAULT ''); INSERT INTO bookings VALUES ('a', 'b')"));
        let computed = "CREATE TABLE bookings (x, id AS (hex(x)));";
        assert!(is_refused(computed));
        assert!(is_refused(&format!("{computed} CREATE VIRTUAL TABLE pragma_table_xinfo USING fts5 (hidden)")));
        assert!(is_refused(
            "CREATE VIRTUAL TABLE bookings USING rtree (id, low, high);
             CREATE TABLE pragma_table_list (schema, name, type);
             INSERT INTO pragma_table_list VALUES ('main', 'bookings', 'table')"
        ));
    }

    #[test]
    fn a_long_default_would_stand_in_every_row() {
        assert!(is_refused(&format!("CREATE TABLE bookings (id TEXT, name TEXT DEFAULT '{}')", "a".repeat(5000))));
    }
}

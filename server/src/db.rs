use std::path::Path;

use anyhow::{Context, bail};
use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;

const MIGRATIONS: &[&str] = &[include_str!("../migrations/0001.sql")];

/// Who is asking and what they may see, filled anew for every request. Someone
/// invited sees a contract, a rule or a collection when it touches a booking
/// they see, or when it is their own.
const SCOPE: &str = "
    CREATE TEMP TABLE me (person_id INTEGER, owner INTEGER);
    CREATE TEMP TABLE visible (account_id INTEGER PRIMARY KEY);
    CREATE TEMP VIEW seen_booking AS SELECT * FROM booking WHERE account_id IN (SELECT account_id FROM visible);
    CREATE TEMP VIEW seen_contract AS SELECT c.* FROM contract c, me
        WHERE me.owner OR c.made_by = me.person_id OR EXISTS (SELECT 1 FROM seen_booking b WHERE b.contract_id = c.id);
    CREATE TEMP VIEW seen_project AS SELECT p.* FROM project p, me
        WHERE me.owner OR p.made_by = me.person_id OR EXISTS (SELECT 1 FROM seen_booking b WHERE b.project_id = p.id);
    CREATE TEMP VIEW seen_rule AS SELECT r.* FROM rule r, me
        WHERE me.owner OR r.made_by = me.person_id
           OR EXISTS (SELECT 1 FROM rule_word w JOIN seen_booking b ON instr(fold(b.name), w.key) WHERE w.rule_id = r.id);";

pub fn open(path: &Path) -> anyhow::Result<Connection> {
    let db = Connection::open(path).with_context(|| format!("open {}", path.display()))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    prepare(db)
}

/// How far the schema of this version goes.
pub fn newest() -> i64 {
    MIGRATIONS.len() as i64
}

/// A database that came out of a backup, brought up to this version. Its file
/// is about to be read once and thrown away.
pub fn unpacked(path: &Path) -> anyhow::Result<Connection> {
    let db = Connection::open(path)?;
    db.pragma_update(None, "trusted_schema", false)?;
    prepare(db)
}

pub fn in_memory() -> anyhow::Result<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn prepare(mut db: Connection) -> anyhow::Result<Connection> {
    db.pragma_update(None, "foreign_keys", true)?;
    // SQLite only lowers ASCII, which would make a search miss every umlaut.
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    db.create_scalar_function("fold", 1, flags, |c| Ok(c.get::<Option<String>>(0)?.map(|t| t.to_lowercase())))?;
    let done: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if done > newest() {
        bail!("the database was written by a newer version of CoinTriumph");
    }
    for (version, sql) in (1i64..).zip(MIGRATIONS).skip(done as usize) {
        let tx = db.transaction()?;
        tx.execute_batch(sql).with_context(|| format!("migration {version}"))?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    db.execute_batch(SCOPE)?;
    db.set_prepared_statement_cache_capacity(64);
    Ok(db)
}

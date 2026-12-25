use std::path::Path;

use anyhow::{Context, bail};
use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;

use crate::sorting::holds;

type Key = [u8; 32];

const MIGRATIONS: &[&str] = &[include_str!("../migrations/0001.sql")];

/// Who is asking and what they may see, filled anew for every request. Someone
/// invited sees a contract, a rule or a collection when it touches a booking
/// they see, or when it is their own. The price of a contract is the last one
/// they see too, while its amount may come from a hidden account. Its name is
/// their own one for as long as they do not see the contract that has it.
const SCOPE: &str = "
    CREATE TEMP TABLE me (person_id INTEGER, owner INTEGER);
    CREATE TEMP TABLE visible (account_id INTEGER PRIMARY KEY);
    CREATE TEMP VIEW seen_booking AS SELECT * FROM booking WHERE account_id IN (SELECT account_id FROM visible);
    CREATE TEMP VIEW seen_contract AS SELECT c.*, coalesce((
            SELECT -coalesce(b.split_sum, b.amount) FROM seen_booking b WHERE b.contract_id = c.id
              AND (SELECT account_id FROM booking WHERE contract_id = c.id ORDER BY day DESC, id DESC LIMIT 1) NOT IN (SELECT account_id FROM visible)
            ORDER BY b.day DESC, b.id DESC LIMIT 1), c.amount) AS price,
            iif(c.alias IS NOT NULL AND c.made_by = me.person_id
                AND NOT EXISTS (SELECT 1 FROM contract o JOIN seen_booking b ON b.contract_id = o.id WHERE fold(o.name) = fold(c.alias)), c.alias, c.name) AS shown
        FROM contract c, me
        WHERE me.owner OR c.made_by = me.person_id OR EXISTS (SELECT 1 FROM seen_booking b WHERE b.contract_id = c.id);
    CREATE TEMP VIEW seen_project AS SELECT p.* FROM project p, me
        WHERE me.owner OR p.made_by = me.person_id OR EXISTS (SELECT 1 FROM seen_booking b WHERE b.project_id = p.id);
    CREATE TEMP VIEW seen_rule AS WITH payee AS MATERIALIZED (SELECT DISTINCT fold(name) AS name FROM seen_booking)
        SELECT r.* FROM rule r, me
        WHERE me.owner OR r.made_by = me.person_id
           OR EXISTS (SELECT 1 FROM rule_word w JOIN payee ON holds(payee.name, w.key) WHERE w.rule_id = r.id);";

/// The database is encrypted with the key from its first page on, its
/// write-ahead log included.
pub fn open(path: &Path, key: &Key) -> anyhow::Result<Connection> {
    let db = keyed(path, key)?;
    db.pragma_update(None, "journal_mode", "WAL").with_context(|| format!("{} does not open with the key beside it", path.display()))?;
    // Temporary files would not be encrypted.
    db.pragma_update(None, "temp_store", "MEMORY")?;
    prepare(db)
}

pub fn keyed(path: &Path, key: &Key) -> anyhow::Result<Connection> {
    let db = Connection::open(path).with_context(|| format!("open {}", path.display()))?;
    db.pragma_update(None, "key", raw(key))?;
    Ok(db)
}

/// The form in which SQLCipher takes a key as it is.
fn raw(key: &Key) -> String {
    format!("x'{}'", hex::encode(key))
}

/// Everything in a new file, encrypted with the key.
pub fn encrypted(db: &mut Connection, path: &Path, key: &Key) -> anyhow::Result<Connection> {
    copied(db, &path.to_string_lossy(), &raw(key), |_| Ok(()))?;
    keyed(path, key)
}

/// Everything as the bytes of a readable file, which is in memory alone.
pub fn readable(db: &mut Connection) -> anyhow::Result<Vec<u8>> {
    copied(db, ":memory:", "", |db| Ok(db.serialize("copy")?.to_vec()))
}

fn copied<T>(db: &mut Connection, path: &str, key: &str, then: impl FnOnce(&mut Connection) -> anyhow::Result<T>) -> anyhow::Result<T> {
    db.execute("ATTACH ? AS copy KEY ?", [path, key])?;
    let done = fill(db).and_then(|()| then(db));
    db.execute("DETACH copy", [])?;
    done
}

fn fill(db: &mut Connection) -> anyhow::Result<()> {
    let tx = db.transaction()?;
    tx.query_row("SELECT sqlcipher_export('copy')", [], |_| Ok(()))?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    tx.pragma_update(Some("copy"), "user_version", version)?;
    Ok(tx.commit()?)
}

/// How far the schema of this version goes.
pub fn newest() -> i64 {
    MIGRATIONS.len() as i64
}

/// A readable database in memory, from the bytes of its file.
pub fn of_bytes(bytes: &[u8]) -> anyhow::Result<Connection> {
    let mut db = Connection::open_in_memory()?;
    db.deserialize_read_exact("main", bytes, bytes.len(), false)?;
    Ok(db)
}

/// A database that came out of a backup, brought up to this version.
pub fn unpacked(bytes: &[u8]) -> anyhow::Result<Connection> {
    let db = of_bytes(bytes)?;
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
    db.create_scalar_function("holds", 2, flags, |c| Ok(holds(&c.get::<String>(0)?, &c.get::<String>(1)?)))?;
    let done: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if done > newest() {
        bail!("the database was written by a newer version of CoinRealm");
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

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    const KEY: Key = [7; 32];

    fn holds(bytes: &[u8], text: &str) -> bool {
        bytes.windows(text.len()).any(|w| w == text.as_bytes())
    }

    fn account(db: &Connection) -> String {
        db.query_row("SELECT name FROM account", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn a_database_goes_from_encrypted_to_readable_and_back() {
        let folder = TempDir::new().unwrap();
        let mut db = open(&folder.path().join("a.db"), &KEY).unwrap();
        db.execute("INSERT INTO account (name) VALUES ('Sparschwein')", []).unwrap();

        let bytes = readable(&mut db).unwrap();
        assert!(bytes.starts_with(b"SQLite format 3") && holds(&bytes, "Sparschwein"));
        let mut plain = unpacked(&bytes).unwrap();
        assert_eq!(account(&plain), "Sparschwein");

        let path = folder.path().join("b.db");
        let again = encrypted(&mut plain, &path, &KEY).unwrap();
        assert_eq!(account(&again), "Sparschwein");
        assert_eq!(again.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)).unwrap(), newest());
        assert!(!holds(&std::fs::read(path).unwrap(), "Sparschwein"));
        // Nothing stays attached that would stand in the way of the next copy.
        readable(&mut db).unwrap();
    }
}

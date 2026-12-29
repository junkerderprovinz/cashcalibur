use std::io::Read;
use std::path::Path;

use anyhow::{Context, bail};
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::sorting::holds;
use crate::sorts::guessed_kind;
use crate::sums::Sum;
use crate::undo;

type Key = [u8; 32];

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001.sql"),
    include_str!("../migrations/0002.sql"),
    include_str!("../migrations/0003.sql"),
    include_str!("../migrations/0004.sql"),
    include_str!("../migrations/0005.sql"),
    include_str!("../migrations/0006.sql"),
    include_str!("../migrations/0007.sql"),
    include_str!("../migrations/0008.sql"),
    include_str!("../migrations/0009.sql"),
    include_str!("../migrations/0010.sql"),
    include_str!("../migrations/0011.sql"),
    include_str!("../migrations/0012.sql"),
    include_str!("../migrations/0013.sql"),
    include_str!("../migrations/0014.sql"),
];

/// Who is asking and what they may see, filled anew for every request. People
/// see a contract or a collection when it touches a booking they see, or when it
/// is their own, and of somebody else's rule the words that fit a payee they both
/// see. A payee that others have named since the rule was made does not count.
/// The price of a contract is the last one they see too, while its amount may
/// come from a hidden account. Where a hidden contract has its name, it has a
/// number behind it that only those get to read who see both.
/// `withheld` has the accounts the assistant must not hear of while it is asked.
const SCOPE: &str = "
    CREATE TEMP TABLE me (person_id INTEGER);
    CREATE TEMP TABLE visible (account_id INTEGER PRIMARY KEY);
    CREATE TEMP TABLE withheld (account_id INTEGER PRIMARY KEY);
    CREATE TEMP VIEW reach AS SELECT holder AS person_id, id AS account_id FROM account UNION ALL SELECT person_id, account_id FROM sees;
    CREATE TEMP VIEW seen_booking AS SELECT * FROM booking WHERE account_id IN (SELECT account_id FROM visible);
    CREATE TEMP VIEW seen_contract AS SELECT c.*, coalesce((
            SELECT -coalesce(b.split_sum, b.amount) FROM seen_booking b WHERE b.contract_id = c.id
              AND (SELECT account_id FROM booking WHERE contract_id = c.id ORDER BY day DESC, id DESC LIMIT 1) NOT IN (SELECT account_id FROM visible)
            ORDER BY b.day DESC, b.id DESC LIMIT 1), c.amount) AS price,
            iif(c.alias IS NOT NULL AND NOT EXISTS (SELECT 1 FROM contract o
                WHERE (fold(o.name) = fold(c.alias) OR fold(o.alias) = fold(c.alias) AND o.id < c.id)
                  AND (o.made_by = me.person_id OR EXISTS (SELECT 1 FROM seen_booking b WHERE b.contract_id = o.id))), c.alias, c.name) AS shown
        FROM contract c, me
        WHERE c.made_by = me.person_id AND NOT EXISTS (SELECT 1 FROM booking WHERE contract_id = c.id AND account_id IN (SELECT account_id FROM withheld))
           OR EXISTS (SELECT 1 FROM seen_booking b WHERE b.contract_id = c.id);
    CREATE TEMP VIEW seen_project AS SELECT p.* FROM project p, me
        WHERE p.made_by = me.person_id OR EXISTS (SELECT 1 FROM seen_booking b WHERE b.project_id = p.id);
    CREATE TEMP VIEW seen_word AS WITH payee AS MATERIALIZED (
            SELECT fold(b.name) AS name, r.person_id, min(iif(coalesce(b.named_by, a.holder) = r.person_id, 0, b.named_at)) AS first
            FROM seen_booking b JOIN account a ON a.id = b.account_id JOIN reach r ON r.account_id = b.account_id GROUP BY 1, 2),
            payees AS MATERIALIZED (SELECT person_id, group_concat(name, char(10)) AS names FROM payee GROUP BY 1)
        SELECT w.* FROM rule_word w JOIN rule r ON r.id = w.rule_id, me
        WHERE r.made_by = me.person_id
           OR EXISTS (SELECT 1 FROM payees WHERE payees.person_id = r.made_by AND holds(payees.names, w.key))
              AND EXISTS (SELECT 1 FROM payee WHERE payee.person_id = r.made_by AND payee.first <= r.chosen_at AND holds(payee.name, w.key));
    CREATE TEMP VIEW seen_rule AS SELECT r.* FROM rule r, me WHERE r.made_by = me.person_id OR r.id IN (SELECT rule_id FROM seen_word);";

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

/// Whether a database opens with this key. Leaves its files as they are.
pub fn opens(path: &Path, key: &Key) -> anyhow::Result<bool> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).with_context(|| format!("open {}", path.display()))?;
    db.pragma_update(None, "key", raw(key))?;
    match db.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(())) {
        Err(e) if e.sqlite_error_code() == Some(ErrorCode::NotADatabase) => Ok(false),
        done => Ok(done.map(|()| true)?),
    }
}

/// Fails unless every page of a database opens. Unlike an `integrity_check` it
/// reads them in order, which even a hard disk does quickly.
pub fn check(db: &Connection) -> anyhow::Result<()> {
    let mut read = db.prepare("PRAGMA cipher_integrity_check")?;
    match read.query([])?.next()? {
        Some(wrong) => bail!("{}", wrong.get::<_, String>(0)?),
        None => Ok(()),
    }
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
    read_in(bytes, bytes.len())
}

pub fn read_in(file: impl Read, size: usize) -> anyhow::Result<Connection> {
    let mut db = Connection::open_in_memory()?;
    db.deserialize_read_exact("main", file, size, false)?;
    Ok(db)
}

/// A database that came out of a backup, brought up to this version. Triggers
/// and views of its own would run during the migrations, so its schema has to be
/// exactly the one its version had.
pub fn unpacked(db: Connection) -> anyhow::Result<Connection> {
    db.pragma_update(None, "trusted_schema", false)?;
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if !(1..=newest()).contains(&version) || plan(&db)? != plan(&migrated(Connection::open_in_memory()?, version as usize)?)? {
        bail!("the schema is not that of version {version}");
    }
    let whole: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if whole != "ok" {
        bail!("{whole}");
    }
    prepare(db)
}

fn plan(db: &Connection) -> rusqlite::Result<Vec<[Option<String>; 4]>> {
    let mut read = db.prepare("SELECT type, name, tbl_name, sql FROM main.sqlite_schema ORDER BY name")?;
    read.query_map([], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]))?.collect()
}

pub fn in_memory() -> anyhow::Result<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn prepare(db: Connection) -> anyhow::Result<Connection> {
    let db = migrated(db, MIGRATIONS.len())?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.execute_batch(SCOPE)?;
    undo::prepare(&db)?;
    db.set_prepared_statement_cache_capacity(64);
    Ok(db)
}

fn migrated(mut db: Connection, to: usize) -> anyhow::Result<Connection> {
    // A migration may put a new table in the place of one that others refer to.
    db.pragma_update(None, "foreign_keys", false)?;
    // What is deleted would otherwise stay in the file until something takes its place.
    db.pragma_update(None, "secure_delete", true)?;
    // SQLite only lowers ASCII, which would make a search miss every umlaut.
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    db.create_scalar_function("fold", 1, flags, |c| Ok(c.get::<Option<String>>(0)?.map(|t| t.to_lowercase())))?;
    db.create_scalar_function("holds", 2, flags, |c| Ok(holds(c.get_raw(0).as_str()?, c.get_raw(1).as_str()?)))?;
    db.create_scalar_function("guessed_kind", 1, flags, |c| Ok(guessed_kind(&c.get::<String>(0)?)))?;
    // The schema has views with sums, also where nothing in it is trusted.
    db.create_aggregate_function("sum", 1, flags | FunctionFlags::SQLITE_INNOCUOUS, Sum)?;
    let done: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if done > newest() {
        bail!("the database was written by a newer version of CashCalibur");
    }
    for (version, sql) in (1i64..).zip(&MIGRATIONS[..to]).skip(done as usize) {
        let tx = db.transaction()?;
        tx.execute_batch(sql).with_context(|| format!("migration {version}"))?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(db)
}

#[cfg(test)]
mod tests {
    use rusqlite::OptionalExtension;
    use tempfile::TempDir;

    use super::*;
    use crate::ids::Id;
    use crate::{contracts, projects};

    const KEY: Key = [7; 32];

    fn holds(bytes: &[u8], text: &str) -> bool {
        bytes.windows(text.len()).any(|w| w == text.as_bytes())
    }

    fn account(db: &Connection) -> String {
        db.query_row("SELECT name FROM account", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn an_older_database_keeps_its_accounts_and_learns_their_sorts() {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("a.db");
        let old = keyed(&path, &KEY).unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.pragma_update(None, "user_version", 1).unwrap();
        let rows = "INSERT INTO account (name, kind, opening) VALUES ('Tagesgeld', 'sparen', 500), ('Kreditkarte', 'bar', -300), ('Mein PayPal', 'bar', 7),
                    ('Kreditkarte Bank', 'giro', 1), ('Haushalt', NULL, 2)";
        old.execute(rows, []).unwrap();
        drop(old);

        let db = open(&path, &KEY).unwrap();
        let mut read = db.prepare("SELECT concat_ws(' ', name, kind, sort, opening) FROM account ORDER BY id").unwrap();
        let rows: Vec<String> = read.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(rows, ["Tagesgeld sparen 500", "Kreditkarte giro kreditkarte -300", "Mein PayPal giro online 7", "Kreditkarte Bank giro 1", "Haushalt 2"]);
    }

    fn of_version(version: usize) -> Connection {
        let old = Connection::open_in_memory().unwrap();
        old.execute_batch(&MIGRATIONS[..version].concat()).unwrap();
        old.pragma_update(None, "user_version", version as i64).unwrap();
        old.execute_batch(
            "INSERT INTO account (name) VALUES ('Giro');
             INSERT INTO booking (account_id, day, name, payee_key, amount) VALUES (1, '2026-12-01', 'Miete', 'miete', -89000);",
        )
        .unwrap();
        old
    }

    #[test]
    fn a_backup_of_every_earlier_version_opens() {
        for version in 1..=MIGRATIONS.len() {
            let new = unpacked(of_bytes(&readable(&mut of_version(version)).unwrap()).unwrap()).unwrap();
            assert_eq!(new.query_row("SELECT name FROM booking", [], |r| r.get::<_, String>(0)).unwrap(), "Miete", "{version}");
            assert_eq!(plan(&new).unwrap(), plan(&in_memory().unwrap()).unwrap(), "{version}");
        }
    }

    #[test]
    fn nothing_runs_on_a_backup_that_brings_a_schema_of_its_own() {
        let endless = "CREATE TABLE more (a);
             CREATE TRIGGER more AFTER UPDATE ON account BEGIN
                 INSERT INTO more WITH RECURSIVE n(a) AS (SELECT 1 UNION ALL SELECT a + 1 FROM n) SELECT a FROM n;
             END;";
        for sql in [
            endless,
            "CREATE VIEW more AS SELECT 1",
            "CREATE INDEX more ON booking (name)",
            "DROP INDEX booking_day",
            "PRAGMA user_version = 0",
            "PRAGMA user_version = -1",
        ] {
            let mut old = of_version(1);
            old.execute_batch(sql).unwrap();
            let version: i64 = old.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
            let db = of_bytes(&readable(&mut old).unwrap()).unwrap();
            db.pragma_update(None, "user_version", version).unwrap();
            assert!(unpacked(db).is_err(), "{sql}");
        }
    }

    #[test]
    fn a_contract_from_before_it_could_have_a_term_is_kept() {
        let mut old = Connection::open_in_memory().unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.pragma_update(None, "user_version", 1).unwrap();
        old.execute(
            "INSERT INTO contract (name, payee_key, amount, day, every, since, notice) VALUES ('Strom', 'strom', 8400, 23, 24, '2025-01', 'Jederzeit')",
            [],
        )
        .unwrap();
        let new = unpacked(of_bytes(&readable(&mut old).unwrap()).unwrap()).unwrap();
        let kept = new.query_row("SELECT name, notice, every, start, term FROM contract", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)));
        assert_eq!(kept.unwrap(), ("Strom".to_owned(), "Jederzeit".to_owned(), 24, None::<String>, None::<i32>));
    }

    #[test]
    fn a_database_from_before_the_common_pot_keeps_what_was_spent() {
        let pot = include_str!("../migrations/0005.sql");
        let db = Connection::open_in_memory().unwrap();
        let older = MIGRATIONS.iter().take_while(|m| **m != pot);
        db.execute_batch(&older.clone().copied().collect::<String>()).unwrap();
        db.pragma_update(None, "user_version", older.count() as i64).unwrap();
        db.execute_batch(
            "INSERT INTO account (name) VALUES ('Giro');
             INSERT INTO category (id, name, kind) VALUES (1, 'Wohnen', NULL), (2, 'Einkommen', 'in');
             INSERT INTO booking (account_id, day, name, payee_key, amount, category_id) VALUES (1, '2026-12-01', 'Miete', 'miete', -89000, 1), (1, '2026-12-01', 'Gehalt', 'gehalt', 100, 2);",
        )
        .unwrap();
        let db = prepare(db).unwrap();
        let spent = db.query_row("SELECT name, amount, counts, top_id FROM spending", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)));
        assert_eq!(spent.unwrap(), ("Miete".to_owned(), -89000, -89000, 1));
        assert_eq!(db.query_row("SELECT count(*) FROM booking", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
    }

    #[test]
    fn people_from_before_there_were_pictures_are_kept_without_one() {
        let pictures = include_str!("../migrations/0007.sql");
        let db = Connection::open_in_memory().unwrap();
        let older = MIGRATIONS.iter().take_while(|m| **m != pictures);
        db.execute_batch(&older.clone().copied().collect::<String>()).unwrap();
        db.pragma_update(None, "user_version", older.count() as i64).unwrap();
        db.execute("INSERT INTO person (name, password) VALUES ('Mara', 'a hash')", []).unwrap();
        let db = prepare(db).unwrap();
        let kept = db.query_row("SELECT name, password, figure, (SELECT count(*) FROM photo) FROM person WHERE id = 2", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        });
        assert_eq!(kept.unwrap(), ("Mara".to_owned(), "a hash".to_owned(), None::<String>, 0));
    }

    #[test]
    fn receipts_from_before_there_were_guarantees_are_kept() {
        let guarantees = include_str!("../migrations/0009.sql");
        let db = Connection::open_in_memory().unwrap();
        let older = MIGRATIONS.iter().take_while(|m| **m != guarantees);
        db.execute_batch(&older.clone().copied().collect::<String>()).unwrap();
        db.pragma_update(None, "user_version", older.count() as i64).unwrap();
        db.execute_batch(
            "INSERT INTO account (name) VALUES ('Giro');
             INSERT INTO booking (account_id, day, name, payee_key, amount, receipt) VALUES (1, '2026-12-01', 'Kaffeemaschine', 'kaffeemaschine', -34900, 'a.jpg');",
        )
        .unwrap();
        let db = prepare(db).unwrap();
        let kept = db.query_row("SELECT name, amount, receipt, guarantee FROM booking", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)));
        assert_eq!(kept.unwrap(), ("Kaffeemaschine".to_owned(), -34900, "a.jpg".to_owned(), None::<String>));
    }

    #[test]
    fn a_goal_from_before_there_were_common_ones_keeps_its_money_and_what_feeds_it() {
        let common = include_str!("../migrations/0010.sql");
        let db = Connection::open_in_memory().unwrap();
        let older = MIGRATIONS.iter().take_while(|m| **m != common);
        db.execute_batch(&older.clone().copied().collect::<String>()).unwrap();
        db.pragma_update(None, "user_version", older.count() as i64).unwrap();
        db.execute_batch(
            "INSERT INTO account (name) VALUES ('Giro');
             INSERT INTO booking (account_id, day, name, payee_key, amount) VALUES (1, '2026-12-01', 'Rate', 'rate', -100);
             INSERT INTO goal VALUES (6, 1, 'Rad', 'rad', 90000, 5000, 1000);
             INSERT INTO feed VALUES (6, 'Rate|1', 1000);
             INSERT INTO fed VALUES (1, 6, 1000);",
        )
        .unwrap();
        let db = prepare(db).unwrap();
        let row = "SELECT concat_ws(' ', g.id, g.name, g.art, target, saved, monthly, person_id, joint_id, f.key, d.amount)
                   FROM goal g JOIN feed f ON f.goal_id = g.id JOIN fed d ON d.goal_id = g.id";
        assert_eq!(db.query_row(row, [], |r| r.get::<_, String>(0)).unwrap(), "6 Rad rad 90000 5000 1000 Rate|1 1000");
        assert_eq!(db.query_row("PRAGMA foreign_key_check", [], |_| Ok(())).optional().unwrap(), None);
        db.execute("DELETE FROM account", []).unwrap();
        assert_eq!(db.query_row("SELECT count(*) FROM feed", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    /// A database from before a migration, with these rows, brought up to date.
    fn migrated(to: &str, rows: &str) -> Connection {
        let db = Connection::open_in_memory().unwrap();
        let older = MIGRATIONS.iter().take_while(|m| **m != to);
        db.execute_batch(&older.clone().copied().collect::<String>()).unwrap();
        db.pragma_update(None, "user_version", older.count() as i64).unwrap();
        db.execute_batch(rows).unwrap();
        let db = prepare(db).unwrap();
        assert_eq!(db.query_row("PRAGMA foreign_key_check", [], |_| Ok(())).optional().unwrap(), None);
        db
    }

    #[test]
    fn a_connected_bank_keeps_its_access_and_its_number_goes_to_no_other() {
        let db = migrated(
            include_str!("../migrations/0011.sql"),
            "INSERT INTO bank VALUES (4, 1, 'Nordbank', 'enable', x'0102', '2027-03-01', '2026-12-01', 'service_down', '2026-12-02', 1, 2);
             INSERT INTO account (name, bank_id) VALUES ('Giro', 4);
             INSERT INTO no_account VALUES (4, 'alt');
             INSERT INTO consent VALUES (x'03', 1, 4, '2026-12-03');",
        );
        let read = |sql: &str| db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        let row = "SELECT concat_ws(' ', id, holder, name, way, hex(access), valid_until, synced_at, trouble, due_at, loading, refusals) FROM bank";
        assert_eq!(read(row), "4 1 Nordbank enable 0102 2027-03-01 2026-12-01 service_down 2026-12-02 1 2");
        assert_eq!(read("SELECT concat_ws(' ', a.bank_id, n.bank_id, c.bank_id) FROM account a, no_account n, consent c"), "4 4 4");

        db.execute_batch("DELETE FROM bank; INSERT INTO bank (name, way) VALUES ('Südbank', 'fints')").unwrap();
        assert_eq!(read("SELECT id || '' FROM bank"), "5");
        assert_eq!(read("SELECT (SELECT count(*) FROM no_account) || (SELECT count(*) FROM consent) || (SELECT count(bank_id) FROM account)"), "000");
    }

    #[test]
    fn rules_collections_and_contracts_stay_as_they_are_and_give_no_number_twice() {
        let db = migrated(
            include_str!("../migrations/0011.sql"),
            "INSERT INTO category (id, name, hue) VALUES (2, 'Freizeit', '1');
             INSERT INTO rule VALUES (7, 2, 'ki', 1);
             INSERT INTO rule_word VALUES (7, 'kino', 'Kino', 0);
             INSERT INTO project (id, name, art, first, last, budget, words, early, made_by) VALUES (5, 'Radtour', 'reisen', '2026-05-01', '2026-05-09', 900, '[\"Rad\"]', 1, 1);
             INSERT INTO contract (id, name, alias, payee_key, amount, typed, typed_after, day, every, since, until, category_id, saving_from, notice, remind, remind_in,
                                   remind_from, papers, made_by, start, term)
             VALUES (6, 'Strom', 'Licht', 'strom', -900, -800, 3, 5, 48, '2026-01', '2027-01', 2, '2026-02', 'bald', 1, '2026-10', '2026-09', 'Akte', 1, '2025-12-01', 24);
             INSERT INTO standing VALUES (3, 6, 1, '2026-06-01', 12);
             INSERT INTO standing_portion VALUES (3, 1, 2);
             INSERT INTO account (id, name) VALUES (1, 'Giro');
             INSERT INTO booking (account_id, day, name, payee_key, amount, contract_id, project_id) VALUES (1, '2026-06-05', 'Strom', 'strom', -900, 6, 5);",
        );
        let read = |sql: &str| db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!(read("SELECT concat_ws(' ', id, category_id, by, made_by, word) FROM rule JOIN rule_word ON rule_id = id"), "7 2 ki 1 Kino");
        let project = "SELECT concat_ws(' ', id, name, art, first, last, budget, words, early, made_by) FROM project";
        assert_eq!(read(project), "5 Radtour reisen 2026-05-01 2026-05-09 900 [\"Rad\"] 1 1");
        let contract =
            "SELECT concat_ws(' ', id, name, alias, payee_key, amount, typed, typed_after, day, every, since, until, category_id, saving_from, notice, remind,
                                         remind_in, remind_from, papers, made_by, start, term) FROM contract";
        assert_eq!(read(contract), "6 Strom Licht strom -900 -800 3 5 48 2026-01 2027-01 2 2026-02 bald 1 2026-10 2026-09 Akte 1 2025-12-01 24");
        assert_eq!(
            read("SELECT concat_ws(' ', id, contract_id, payer_id, since, seen, weight) FROM standing JOIN standing_portion ON standing_id = id"),
            "3 6 1 2026-06-01 12 2"
        );
        assert_eq!(read("SELECT concat_ws(' ', contract_id, project_id) FROM booking"), "6 5");

        db.execute_batch(
            "UPDATE clock SET rev = rev + 1; UPDATE contract SET name = 'Ökostrom';
             DELETE FROM rule; DELETE FROM project; INSERT INTO rule (category_id, by) VALUES (2, 'du');
             INSERT INTO project (name, art, first, last) VALUES ('Neu', 'reisen', '2026-05-01', '2026-05-09');",
        )
        .unwrap();
        assert_eq!(read("SELECT iif(rev = (SELECT rev FROM clock), 'new', 'old') FROM booking"), "new", "a new name reaches the clients");
        assert_eq!(read("SELECT rule.id || ' ' || project.id FROM rule, project"), "8 6");
    }

    #[test]
    fn a_booking_from_before_its_author_was_known_keeps_belonging_to_what_was_there() {
        let db = migrated(
            include_str!("../migrations/0011.sql"),
            "UPDATE clock SET rev = 40;
             INSERT INTO person (id, name) VALUES (2, 'Mara');
             INSERT INTO account (id, name, holder) VALUES (1, 'Giro', 1), (2, 'Maras Konto', 2);
             INSERT INTO sees VALUES (2, 1), (1, 2);
             INSERT INTO booking (account_id, day, name, payee_key, amount) VALUES (2, '2026-12-01', 'Kino am Ring', 'kino am ring', -1000);
             INSERT INTO category (id, name, hue) VALUES (2, 'Freizeit', '1');
             INSERT INTO rule (id, category_id, by, made_by) VALUES (7, 2, 'du', 1);
             INSERT INTO rule_word (rule_id, key, word, position) VALUES (7, 'kino', 'Kino', 0), (7, 'oper', 'Oper', 1);
             INSERT INTO contract (name, payee_key, amount, day, since, made_by) VALUES ('Kino', 'kino am ring', 1000, 1, '2026-12', 1);
             INSERT INTO project (name, art, first, last, words, made_by) VALUES ('Stadt', 'reisen', '2026-12-01', '2026-12-31', '[\"Kino\"]', 1);
             INSERT INTO goal (id, account_id, name, art, target, person_id, joint_id) VALUES (3, 2, 'Rad', 'rad', 1, NULL, NULL), (4, 2, 'Sofa', 'sofa', 1, 1, 4);",
        );
        let read = |sql: &str| db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        db.execute_batch("INSERT INTO temp.me VALUES (1); INSERT INTO temp.visible VALUES (1), (2);").unwrap();
        projects::gather(&db, Id(1)).unwrap();
        contracts::link(&db).unwrap();
        assert_eq!(read("SELECT contract_id || ' ' || project_id FROM booking"), "1 1");
        assert_eq!(read("SELECT group_concat(made_by ORDER BY id) FROM goal"), "2,1");

        db.execute_batch("UPDATE temp.me SET person_id = 2;").unwrap();
        assert_eq!(read("SELECT group_concat(word) FROM temp.seen_word"), "Kino");
    }

    #[test]
    fn names_from_before_they_had_an_end_are_shortened_and_stay_apart() {
        let long = "x".repeat(5000);
        let rows = format!(
            "INSERT INTO category (id, name) VALUES (1, '{long}'), (2, '{long}'), (3, substr('{long}', 1, 600));
             INSERT INTO account (name, holder) VALUES ('{long}', 1), ('{long}y', 1);
             INSERT INTO contract (name, alias, payee_key, amount, day, since, made_by) VALUES ('{long}', '{long}', 'strom', 1, 1, '2026-01', 1);"
        );
        let db = migrated(include_str!("../migrations/0012.sql"), &rows);
        let read = |sql: &str| db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!(read("SELECT group_concat(length(name) ORDER BY id) FROM category"), "502,502,600");
        assert_eq!(read("SELECT count(DISTINCT name) || '-' || max(length(name)) FROM account"), "2-502");
        assert_eq!(read("SELECT length(name) || '-' || length(alias) FROM contract"), "502-502");
    }

    #[test]
    fn whoever_saw_an_account_before_people_were_asked_goes_on_seeing_it() {
        let db = migrated(
            include_str!("../migrations/0013.sql"),
            "INSERT INTO person (id, name) VALUES (2, 'Mara'); INSERT INTO account (name) VALUES ('Giro'); INSERT INTO sees VALUES (2, 1);",
        );
        let read = |sql: &str| db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((read("SELECT count(*) FROM temp.reach WHERE person_id = 2"), read("SELECT count(*) FROM offer")), (1, 0));
    }

    #[test]
    fn a_database_goes_from_encrypted_to_readable_and_back() {
        let folder = TempDir::new().unwrap();
        let mut db = open(&folder.path().join("a.db"), &KEY).unwrap();
        db.execute("INSERT INTO account (name) VALUES ('Sparschwein')", []).unwrap();

        let bytes = readable(&mut db).unwrap();
        assert!(bytes.starts_with(b"SQLite format 3") && holds(&bytes, "Sparschwein"));
        let mut plain = unpacked(of_bytes(&bytes).unwrap()).unwrap();
        assert_eq!(account(&plain), "Sparschwein");

        let path = folder.path().join("b.db");
        let again = encrypted(&mut plain, &path, &KEY).unwrap();
        assert_eq!(account(&again), "Sparschwein");
        assert_eq!(again.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)).unwrap(), newest());
        assert!(!holds(&std::fs::read(path).unwrap(), "Sparschwein"));
        // Nothing stays attached that would stand in the way of the next copy.
        readable(&mut db).unwrap();
    }

    #[test]
    fn a_database_for_two_becomes_one_for_many_and_keeps_its_data() {
        let people = include_str!("../migrations/0004.sql");
        let db = Connection::open_in_memory().unwrap();
        let older = MIGRATIONS.iter().take_while(|m| **m != people);
        db.execute_batch(&older.clone().copied().collect::<String>()).unwrap();
        db.pragma_update(None, "user_version", older.count() as i64).unwrap();
        db.execute_batch(
            "INSERT INTO person (name) VALUES ('Mara');
             INSERT INTO bank (id, name, way) VALUES (4, 'Nordbank', 'fints');
             INSERT INTO no_account VALUES (4, 'alt');
             INSERT INTO account (name, bank_id) VALUES ('Giro', 4), ('Geheim', NULL);
             INSERT INTO sees VALUES (2, 1);
             INSERT INTO moved_in VALUES ('app', 'Konto', 1), ('app', 'Tresor', 2);
             INSERT INTO category (id, name, monthly_limit) VALUES (7, 'Freizeit', 20000), (8, 'Wohnen', NULL);
             INSERT INTO rule (id, category_id, by) VALUES (3, 7, 'du');
             INSERT INTO rule_word VALUES ('kino', 'Kino', 3, 0);
             INSERT INTO no_contract VALUES ('chor');
             INSERT INTO share VALUES ('DE0005140008');
             INSERT INTO contract (name, payee_key, amount, day, since, made_by) VALUES ('Strom', 'strom', 1, 1, '2026-01', NULL), ('Rad', 'rad', 1, 1, '2026-01', 2);
             INSERT INTO booking (account_id, day, name, payee_key, amount) VALUES (1, '2026-12-01', 'Kino', 'kino', -100), (2, '2026-12-01', 'Bar', 'bar', -100);",
        )
        .unwrap();

        let db = prepare(db).unwrap();
        let read = |sql: &str| db.query_row(sql, [], |r| r.get::<_, Option<String>>(0)).unwrap().unwrap_or_default();
        assert_eq!(read("SELECT group_concat(name || holder || coalesce(bank_id, '-')) FROM account"), "Giro14,Geheim1-");
        assert_eq!(read("SELECT name || holder || way FROM bank WHERE id = 4"), "Nordbank1fints");
        assert_eq!(read("SELECT group_concat(person_id || name) FROM moved_in ORDER BY 1"), "1Konto,1Tresor,2Konto");
        assert_eq!(read("SELECT group_concat(person_id || '-' || category_id || '-' || amount) FROM monthly_limit"), "1-7-20000,2-7-20000");
        assert_eq!(read("SELECT group_concat(person_id || payee_key) FROM no_contract"), "1chor,2chor");
        assert_eq!(read("SELECT group_concat(name || made_by) FROM contract"), "Strom1,Rad2");
        assert_eq!(read("SELECT group_concat(assisted) FROM person"), "1,0");
        assert_eq!(read("SELECT word FROM rule_word WHERE rule_id = 3"), "Kino");
        assert_eq!(read("SELECT group_concat(name ORDER BY id) FROM booking"), "Kino,Bar");
        assert_eq!(db.query_row("PRAGMA foreign_key_check", [], |_| Ok(())).optional().unwrap(), None);

        db.execute_batch("DELETE FROM bank; DELETE FROM person WHERE id = 1").unwrap();
        assert_eq!(read("SELECT count(*) || '' FROM no_account"), "0");
        assert_eq!(read("SELECT group_concat(account_id) FROM gone"), "1,2");
    }
}

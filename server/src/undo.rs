//! Takes back a change for a while after it was made. Everything for it lies in
//! temporary tables, so it is in no backup and gone after a restart.

use rusqlite::{Connection, ErrorCode, OptionalExtension, params};

use crate::auth::Who;
use crate::error::{Error, Result};
use crate::secrets::random;

/// What a change can touch. Parents come before the tables that refer to them.
const TABLES: [&str; 22] = [
    "account",
    "crossing",
    "category",
    "monthly_limit",
    "tax_category",
    "project",
    "contract",
    "no_contract",
    "standing",
    "standing_portion",
    "loan",
    "goal",
    "feed",
    "rule",
    "rule_word",
    "booking",
    "tax_booking",
    "fed",
    "common",
    "portion",
    "settlement",
    "carried",
];

/// What the app fills in by itself and so says nothing about somebody having
/// changed a booking.
const BESIDE: [&str; 6] = ["rev", "named_at", "looked", "idea_id", "hint", "hint_art"];

const SECONDS: i64 = 600;

/// How many changes of one person are kept, and how many characters in all.
/// They lie in memory.
const MOST: i64 = 20;
const LARGEST: i64 = 32 << 20;

const CHANGED: Error = Error::Invalid("undo_changed");

/// The conditions over the columns of a table that the statements here are put
/// together from.
struct Shape {
    table: &'static str,
    columns: Vec<String>,
    key: Vec<String>,
}

impl Shape {
    fn of(db: &Connection, table: &'static str) -> rusqlite::Result<Shape> {
        Ok(Shape {
            table,
            columns: texts(db, "SELECT name FROM pragma_table_info(?, 'main')", table)?,
            key: texts(db, "SELECT name FROM pragma_table_info(?, 'main') WHERE pk ORDER BY pk", table)?,
        })
    }

    fn all(db: &Connection) -> rusqlite::Result<Vec<Shape>> {
        TABLES.into_iter().map(|table| Shape::of(db, table)).collect()
    }

    /// Whether two rows have the same key.
    fn same(&self, a: &str, b: &str) -> String {
        self.key.iter().map(|c| format!("{a}.\"{c}\" = {b}.\"{c}\"")).collect::<Vec<_>>().join(" AND ")
    }

    fn list(&self, columns: &[String], of: &str) -> String {
        columns.iter().map(|c| format!("{of}\"{c}\"")).collect::<Vec<_>>().join(", ")
    }

    /// A condition for every column that somebody can change.
    fn each(&self, condition: impl Fn(&str) -> String) -> String {
        let list = self.columns.iter().filter(|c| !BESIDE.contains(&c.as_str()));
        list.map(|c| format!("({})", condition(&format!("\"{c}\"")))).collect::<Vec<_>>().join(" AND ")
    }
}

fn texts(db: &Connection, sql: &str, of: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare(sql)?.query_map([of], |r| r.get(0))?.collect()
}

/// Lets the database write down what each row was before its first change. The
/// temporary triggers run ahead of those of the schema, which change the same
/// rows once more.
pub fn prepare(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TEMP TABLE undo (id INTEGER PRIMARY KEY, token TEXT NOT NULL, person_id INTEGER NOT NULL, at INTEGER NOT NULL DEFAULT (unixepoch()), size INTEGER NOT NULL DEFAULT 0);
         CREATE TEMP TABLE undo_sees (undo INTEGER, account_id INTEGER);
         CREATE TEMP TABLE recording (undo INTEGER);",
    )?;
    for shape in Shape::all(db)? {
        let Shape { table, columns, key } = &shape;
        let known = |row: &str| format!("SELECT 1 FROM was_{table} w WHERE w.undo = r.undo AND {}", shape.same("w", row));
        let columns = |of: &str| shape.list(columns, of);
        let keys = |of: &str| shape.list(key, of);
        let kept = format!("INSERT INTO was_{table} SELECT r.undo, 1, {} FROM recording r WHERE NOT EXISTS ({});", columns("old."), known("old"));
        db.execute_batch(&format!(
            "CREATE TEMP TABLE was_{table} AS SELECT 0 AS undo, 0 AS existed, * FROM main.{table} WHERE false;
             CREATE TEMP TABLE now_{table} AS SELECT 0 AS undo, * FROM main.{table} WHERE false;
             CREATE INDEX temp.was_{table}_key ON was_{table} (undo, {keys});
             CREATE INDEX temp.now_{table}_key ON now_{table} (undo, {keys});
             CREATE TEMP TRIGGER undo_insert_{table} AFTER INSERT ON main.{table} WHEN EXISTS (SELECT 1 FROM recording) BEGIN
                 INSERT INTO was_{table} (undo, existed, {keys}) SELECT r.undo, 0, {new} FROM recording r WHERE NOT EXISTS ({unknown});
             END;
             CREATE TEMP TRIGGER undo_update_{table} BEFORE UPDATE ON main.{table} WHEN EXISTS (SELECT 1 FROM recording) BEGIN {kept} END;
             CREATE TEMP TRIGGER undo_delete_{table} BEFORE DELETE ON main.{table} WHEN EXISTS (SELECT 1 FROM recording) BEGIN {kept} END;",
            keys = keys(""),
            new = keys("new."),
            unknown = known("new"),
        ))?;
    }
    Ok(())
}

/// Writes down everything that changes from here to the end of the transaction
/// and returns what takes it back.
pub fn record(db: &Connection, who: &Who) -> Result<String> {
    forget_old(db)?;
    let token = hex::encode(random::<16>()?);
    db.execute("INSERT INTO temp.undo (token, person_id) VALUES (?, ?)", params![token, who.person])?;
    db.execute("DELETE FROM temp.recording", [])?;
    db.execute("INSERT INTO temp.recording VALUES (?)", [db.last_insert_rowid()])?;
    db.execute("INSERT INTO temp.undo_sees SELECT undo, account_id FROM temp.recording, temp.visible", [])?;
    Ok(token)
}

/// Keeps what the change has made of the rows, once nothing follows any more.
/// One that reaches into what somebody else has saved cannot be taken back, nor
/// one that is too large to be kept.
pub fn finish(db: &Connection) -> Result {
    if !db.query_row("SELECT EXISTS (SELECT 1 FROM temp.recording)", [], |r| r.get(0))? {
        return Ok(());
    }
    if reaches_others(db)? {
        forget(db, "id IN (SELECT undo FROM temp.recording)")?;
    }
    let shapes = Shape::all(db)?;
    for Shape { table, columns, .. } in &shapes {
        let size = columns.iter().map(|c| format!("coalesce(length(\"{c}\"), 0)")).collect::<Vec<_>>().join(" + ");
        let sql = format!(
            "UPDATE temp.undo SET size = size + (SELECT coalesce(sum({size}), 0) FROM temp.was_{table} WHERE undo = id) WHERE id IN (SELECT undo FROM temp.recording)"
        );
        db.execute(&sql, [])?;
    }
    let kept =
        "SELECT id, row_number() OVER newest AS nth, total(size) OVER newest AS size FROM temp.undo WINDOW newest AS (PARTITION BY person_id ORDER BY id DESC)";
    forget(db, &format!("id IN (SELECT id FROM ({kept}) WHERE nth > {MOST} OR size > {LARGEST})"))?;
    for shape in shapes {
        let (table, same) = (shape.table, shape.same("w", "t"));
        db.execute(
            &format!("INSERT INTO temp.now_{table} SELECT w.undo, t.* FROM temp.was_{table} w JOIN temp.recording USING (undo) JOIN main.{table} t ON {same}"),
            [],
        )?;
    }
    db.execute("DELETE FROM temp.recording", [])?;
    Ok(())
}

/// Whether what is being recorded changes the part of somebody else in a common
/// goal, or what feeds it. Their parts are also written again with nothing new
/// in them, which does not count.
fn reaches_others(db: &Connection) -> Result<bool> {
    let goal = Shape::of(db, "goal")?;
    let (same, each) = (goal.same("t", "was_goal"), goal.each(|c| format!("t.{c} IS was_goal.{c}")));
    db.execute(
        &format!("DELETE FROM temp.was_goal WHERE undo IN (SELECT undo FROM temp.recording) AND EXISTS (SELECT 1 FROM main.goal t WHERE {same} AND {each})"),
        [],
    )?;
    let sql = "WITH part AS (
                   SELECT undo, id FROM temp.was_goal
                   UNION ALL SELECT undo, goal_id FROM temp.was_feed
                   UNION ALL SELECT undo, goal_id FROM temp.was_fed
               ), whose AS (SELECT undo, id, person_id FROM temp.was_goal UNION ALL SELECT r.undo, g.id, g.person_id FROM temp.recording r, main.goal g)
               SELECT EXISTS (SELECT 1 FROM temp.recording JOIN part USING (undo) JOIN whose USING (undo, id) WHERE person_id <> (SELECT person_id FROM temp.me))";
    Ok(db.query_row(sql, [], |r| r.get(0))?)
}

/// Whether a change can still be taken back.
pub fn holds(db: &Connection, token: &str) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS (SELECT 1 FROM temp.undo WHERE token = ?)", [token], |r| r.get(0))?)
}

/// Drops what is too old to be taken back.
pub fn forget_old(db: &Connection) -> Result {
    forget(db, &format!("at < unixepoch() - {SECONDS}"))
}

/// Drops everything, for a database that has become another one.
pub fn forget_all(db: &Connection) -> Result {
    forget(db, "true")
}

fn forget(db: &Connection, which: &str) -> Result {
    if db.execute(&format!("DELETE FROM temp.undo WHERE {which}"), [])? == 0 {
        return Ok(());
    }
    for table in TABLES {
        db.execute_batch(&format!(
            "DELETE FROM temp.was_{table} WHERE undo NOT IN (SELECT id FROM temp.undo); DELETE FROM temp.now_{table} WHERE undo NOT IN (SELECT id FROM temp.undo);"
        ))?;
    }
    db.execute("DELETE FROM temp.undo_sees WHERE undo NOT IN (SELECT id FROM temp.undo)", [])?;
    Ok(())
}

/// Puts every row back to what it was before a change, or fails if somebody has
/// touched one of them since.
pub fn take_back(db: &Connection, who: &Who, token: &str) -> Result {
    forget_old(db)?;
    let sql = "SELECT id FROM temp.undo WHERE token = ? AND person_id = ?";
    let id: i64 = db.query_row(sql, params![token, who.person], |r| r.get(0)).optional()?.ok_or(Error::Invalid("undo_over"))?;
    let hidden = "SELECT EXISTS (SELECT 1 FROM temp.undo_sees WHERE undo = ? AND account_id IN (SELECT id FROM account) AND account_id NOT IN temp.visible)";
    if db.query_row(hidden, [id], |r| r.get(0))? {
        return Err(CHANGED);
    }
    // What has gone out of sight since is not theirs to change.
    let moved = "SELECT EXISTS (SELECT 1 FROM temp.was_booking w JOIN booking b ON b.id = w.id JOIN temp.undo_sees s ON s.undo = w.undo AND s.account_id = w.account_id
                                WHERE w.undo = ?1 AND b.account_id NOT IN temp.visible)
                     OR EXISTS (SELECT 1 FROM temp.was_goal w JOIN goal g ON g.id = w.id JOIN temp.undo_sees s ON s.undo = w.undo AND s.account_id = w.account_id
                                WHERE w.undo = ?1 AND g.account_id NOT IN temp.visible)";
    if db.query_row(moved, [id], |r| r.get(0))? {
        return Err(CHANGED);
    }
    if !who.owner {
        // The owner may also change what is hidden, such as by deleting a category.
        for table in ["contract", "project", "rule"] {
            must_not(
                db,
                &format!(
                    "SELECT 1 FROM temp.was_{table} w JOIN {table} t ON t.id = w.id WHERE w.undo = ? AND w.existed AND t.id NOT IN (SELECT id FROM temp.seen_{table})"
                ),
                id,
            )?;
        }
    }
    let shapes = Shape::all(db)?;
    for shape in &shapes {
        must_not(db, &touched_since(shape), id)?;
    }
    record(db, who)?;
    put_back(db, &shapes, id).map_err(|e| match e.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => CHANGED,
        _ => e.into(),
    })?;
    for shape in &shapes {
        must_not(db, &strayed(shape), id)?;
    }
    // A name that comes back is as new as any other to what was made in between.
    db.execute(
        "UPDATE booking SET named_at = (SELECT rev FROM clock) FROM temp.was_booking w LEFT JOIN temp.now_booking n ON n.undo = w.undo AND n.id = w.id
         WHERE w.undo = ? AND w.existed AND booking.id = w.id AND n.named_at IS NOT w.named_at",
        [id],
    )?;
    // A goal can have become a common one since.
    let differs = "SELECT EXISTS (SELECT 1 FROM goal g JOIN goal j ON j.id = g.joint_id WHERE (g.name, g.art, g.target) <> (j.name, j.art, j.target))";
    if reaches_others(db)? || db.query_row(differs, [], |r| r.get(0))? {
        return Err(CHANGED);
    }
    db.execute("DELETE FROM gone WHERE booking_id IN (SELECT id FROM temp.was_booking WHERE undo = ?) AND booking_id IN (SELECT id FROM booking)", [id])?;
    forget(db, &format!("id = {id} OR id IN (SELECT undo FROM temp.recording)"))?;
    db.execute("DELETE FROM temp.recording", [])?;
    Ok(())
}

fn must_not(db: &Connection, condition: &str, undo: i64) -> Result {
    if db.query_row(&format!("SELECT EXISTS ({condition})"), [undo], |r| r.get(0))? { Err(CHANGED) } else { Ok(()) }
}

/// Rows that are not as the change has left them. Of one that was there before,
/// only what the change has touched counts.
fn touched_since(shape: &Shape) -> String {
    let (table, first) = (shape.table, &shape.key[0]);
    let (was, now, kept, same) =
        (shape.same("n", "w"), shape.same("t", "w"), shape.each(|c| format!("w.{c} IS n.{c} OR t.{c} IS n.{c}")), shape.each(|c| format!("t.{c} IS n.{c}")));
    format!(
        "SELECT 1 FROM temp.was_{table} w LEFT JOIN temp.now_{table} n ON n.undo = w.undo AND {was} LEFT JOIN main.{table} t ON {now}
         WHERE w.undo = ?1 AND CASE WHEN n.undo IS NULL THEN t.\"{first}\" IS NOT NULL WHEN t.\"{first}\" IS NULL THEN true WHEN w.existed THEN NOT ({kept}) ELSE NOT ({same}) END"
    )
}

fn put_back(db: &Connection, shapes: &[Shape], undo: i64) -> rusqlite::Result<()> {
    for shape in shapes.iter().rev() {
        let (table, same) = (shape.table, shape.same("w", shape.table));
        db.execute(&format!("DELETE FROM main.{table} WHERE EXISTS (SELECT 1 FROM temp.was_{table} w WHERE w.undo = ? AND NOT w.existed AND {same})"), [undo])?;
    }
    for shape in shapes {
        let (table, was, now) = (shape.table, shape.same("n", "w"), shape.same("t", "w"));
        let columns = shape.list(&shape.columns, "");
        db.execute(
            &format!(
                "INSERT INTO main.{table} ({columns}) SELECT {columns} FROM temp.was_{table} w WHERE w.undo = ?1 AND w.existed
                 AND NOT EXISTS (SELECT 1 FROM temp.now_{table} n WHERE n.undo = w.undo AND {was}) AND NOT EXISTS (SELECT 1 FROM main.{table} t WHERE {now})"
            ),
            [undo],
        )?;
        let set = shape.columns.iter().filter(|c| *c != "rev" && !shape.key.contains(c));
        let set = set.map(|c| format!("\"{c}\" = iif(w.\"{c}\" IS n.\"{c}\", {table}.\"{c}\", w.\"{c}\")")).collect::<Vec<_>>().join(", ");
        if !set.is_empty() {
            let row = shape.same("w", table);
            db.execute(
                &format!("UPDATE main.{table} SET {set} FROM temp.was_{table} w JOIN temp.now_{table} n ON n.undo = w.undo AND {was} WHERE w.undo = ?1 AND w.existed AND {row}"),
                [undo],
            )?;
        }
    }
    Ok(())
}

/// Rows that have not become what they were, and others that changed along with
/// them, such as money that was tied since to a part that goes again.
fn strayed(shape: &Shape) -> String {
    let (table, first) = (shape.table, &shape.key[0]);
    let (was, now, own) = (shape.same("n", "w"), shape.same("t", "w"), shape.same("o", "w"));
    let (kept, same) = (shape.each(|c| format!("w.{c} IS n.{c} OR t.{c} IS w.{c}")), shape.each(|c| format!("t.{c} IS w.{c}")));
    format!(
        "SELECT 1 FROM temp.was_{table} w LEFT JOIN temp.now_{table} n ON n.undo = w.undo AND {was} LEFT JOIN main.{table} t ON {now}
         WHERE w.undo = ?1 AND CASE WHEN NOT w.existed THEN t.\"{first}\" IS NOT NULL WHEN t.\"{first}\" IS NULL THEN true WHEN n.undo IS NULL THEN NOT ({same}) ELSE NOT ({kept}) END
         UNION ALL
         SELECT 1 FROM temp.was_{table} w JOIN temp.recording USING (undo) LEFT JOIN main.{table} t ON {now}
         WHERE NOT EXISTS (SELECT 1 FROM temp.was_{table} o WHERE o.undo = ?1 AND {own}) AND (NOT w.existed OR t.\"{first}\" IS NULL OR NOT ({same}))"
    )
}

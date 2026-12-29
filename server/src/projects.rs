use rusqlite::{Connection, ToSql, params};
use serde::{Deserialize, Serialize};

use crate::bookings::NAMER;
use crate::contracts::is_false;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::limits;
use crate::people;

/// How many collections one person can have.
const MOST: i64 = 200;

/// Bookings of any category that belong together, such as those of one
/// holiday. Those with one of its words come in by themselves, `early` also
/// the ones from before its first day.
#[derive(Serialize, Deserialize)]
pub struct Project {
    id: Option<Id>,
    name: String,
    art: String,
    from: String,
    to: String,
    budget: Option<i64>,
    #[serde(default)]
    words: Vec<String>,
    #[serde(default)]
    early: bool,
    /// Only somebody else may change it.
    #[serde(skip_serializing_if = "is_false", skip_deserializing)]
    theirs: bool,
}

pub fn list(db: &Connection) -> Result<Vec<Project>> {
    let mut read = db.prepare(&format!(
        "SELECT id, name, art, first, last, budget, words, early, {} FROM temp.seen_project t ORDER BY id",
        people::makers_alone("project")
    ))?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let words: String = r.get(6)?;
        list.push(Project {
            id: r.get(0)?,
            name: r.get(1)?,
            art: r.get(2)?,
            from: r.get(3)?,
            to: r.get(4)?,
            budget: r.get(5)?,
            words: serde_json::from_str(&words)?,
            early: r.get(7)?,
            theirs: r.get(8)?,
        });
    }
    Ok(list)
}

pub fn find(db: &Connection, id: &str) -> Result<Id> {
    Ok(db.query_row("SELECT id FROM temp.seen_project WHERE id = CAST(? AS INTEGER)", [id], |r| r.get(0))?)
}

/// Finds a collection for a change of it.
fn find_open(db: &Connection, id: Id) -> Result<Id> {
    let id = find(db, &id.to_string())?;
    let theirs = format!("SELECT {} FROM project t WHERE id = ?", people::makers_alone("project"));
    if db.query_row(&theirs, [id], |r| r.get(0))? { Err(Error::Invalid("project_hidden")) } else { Ok(id) }
}

#[derive(Serialize)]
pub struct Saved {
    id: Id,
    added: usize,
}

/// Saves a collection and says how many bookings its words brought in. For
/// whoever made it, those that others have entered so far belong to it too.
pub fn put(db: &Connection, new: Project) -> Result<Saved> {
    let name = limits::name(&new.name)?;
    limits::written_day(&new.from)?;
    limits::written_day(&new.to)?;
    let words = limits::words(&new.words)?;
    let id = match new.id {
        Some(id) => find_open(db, id)?,
        None => {
            if db.query_row("SELECT count(*) >= ? FROM project WHERE made_by = (SELECT person_id FROM temp.me)", [MOST], |r| r.get(0))? {
                return Err(Error::Invalid("too_many"));
            }
            db.execute("INSERT INTO project (name, art, first, last, made_by) VALUES ('', '', '', '', (SELECT person_id FROM temp.me))", [])?;
            Id(db.last_insert_rowid())
        }
    };
    db.execute(
        "UPDATE project SET name = ?, art = ?, first = ?, last = ?, budget = ?, words = ?, early = ?,
                chosen_at = iif(made_by = (SELECT person_id FROM temp.me), (SELECT rev FROM clock), chosen_at) WHERE id = ?",
        params![name, new.art, new.from, new.to, new.budget, serde_json::to_string(&words)?, new.early, id],
    )?;
    Ok(Saved { id, added: fill(db, "p.id = ?", "true", id)? })
}

/// Puts a new booking into the collection whose words it fits. Everybody who
/// sees it sees the collection then, so one that somebody else has entered needs
/// others from that account in there. So do its note and its category, which
/// anybody who sees it can write.
pub fn gather(db: &Connection, booking: Id) -> Result {
    let known = format!("({FROM_THERE} OR NOT EXISTS (SELECT 1 FROM temp.reach WHERE account_id = b.account_id AND person_id <> p.made_by))");
    fill(db, "b.id = ?", &known, booking)?;
    Ok(())
}

/// Whether a collection `p` has bookings from the account of `b`.
const FROM_THERE: &str = "EXISTS (SELECT 1 FROM booking o WHERE o.project_id = p.id AND o.account_id = b.account_id)";

/// `known` says when the note and the category of a booking `b` count.
fn fill(db: &Connection, only: &str, known: &str, id: impl ToSql) -> Result<usize> {
    let sql = format!(
        "UPDATE booking AS b SET project_id = p.id FROM project p
         WHERE {only} AND b.project_id IS NULL AND NOT b.no_project AND b.account_id IN temp.visible
           AND b.account_id IN (SELECT account_id FROM temp.reach WHERE person_id = p.made_by)
           AND ({NAMER} = p.made_by OR b.named_at <= p.chosen_at OR {FROM_THERE})
           AND b.amount < 0 AND NOT b.aside AND NOT b.fix AND b.contract_id IS NULL AND b.route_from IS NULL
           AND b.day <= p.last AND (p.early OR b.day >= p.first)
           AND EXISTS (SELECT 1 FROM (SELECT fold(concat_ws(' ', b.name, b.purpose, iif({known}, concat_ws(' ', coalesce(b.note, b.hint),
                    (SELECT concat_ws(' ', t.name, c.name) FROM category c LEFT JOIN category t ON t.id = c.parent_id WHERE c.id = b.category_id)), NULL))) AS text)
               CROSS JOIN json_each(p.words) w WHERE instr(text, fold(w.value)))"
    );
    Ok(db.execute(&sql, [id])?)
}

pub fn remove(db: &Connection, id: Id) -> Result {
    db.execute("DELETE FROM project WHERE id = ?", [find_open(db, id)?])?;
    Ok(())
}

use rusqlite::{Connection, ToSql, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::ids::Id;
use crate::limits;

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
}

pub fn list(db: &Connection) -> Result<Vec<Project>> {
    let mut read = db.prepare("SELECT id, name, art, first, last, budget, words, early FROM temp.seen_project ORDER BY id")?;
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
        });
    }
    Ok(list)
}

pub fn find(db: &Connection, id: &str) -> Result<Id> {
    Ok(db.query_row("SELECT id FROM temp.seen_project WHERE id = CAST(? AS INTEGER)", [id], |r| r.get(0))?)
}

#[derive(Serialize)]
pub struct Saved {
    id: Id,
    added: usize,
}

/// Saves a collection and says how many bookings its words brought in.
pub fn put(db: &Connection, new: Project) -> Result<Saved> {
    let name = limits::name(&new.name)?;
    limits::written_day(&new.from)?;
    limits::written_day(&new.to)?;
    let words = limits::words(&new.words)?;
    let id = match new.id {
        Some(id) => find(db, &id.to_string())?,
        None => {
            db.execute("INSERT INTO project (name, art, first, last, made_by) VALUES ('', '', '', '', (SELECT person_id FROM temp.me))", [])?;
            Id(db.last_insert_rowid())
        }
    };
    db.execute(
        "UPDATE project SET name = ?, art = ?, first = ?, last = ?, budget = ?, words = ?, early = ? WHERE id = ?",
        params![name, new.art, new.from, new.to, new.budget, serde_json::to_string(&words)?, new.early, id],
    )?;
    Ok(Saved { id, added: fill(db, "p.id = ?", id)? })
}

/// Puts a new booking into the collection whose words it fits.
pub fn gather(db: &Connection, booking: Id) -> Result {
    fill(db, "booking.id = ?", booking)?;
    Ok(())
}

fn fill(db: &Connection, only: &str, id: impl ToSql) -> Result<usize> {
    let sql = format!(
        "UPDATE booking SET project_id = p.id FROM project p
         WHERE {only} AND booking.project_id IS NULL AND NOT booking.no_project AND booking.account_id IN temp.visible
           AND booking.account_id IN (SELECT account_id FROM temp.reach WHERE person_id = p.made_by)
           AND booking.amount < 0 AND NOT booking.aside AND NOT booking.fix AND booking.contract_id IS NULL AND booking.route_from IS NULL
           AND booking.day <= p.last AND (p.early OR booking.day >= p.first)
           AND EXISTS (SELECT 1 FROM json_each(p.words) w WHERE instr(
               fold(concat_ws(' ', booking.name, booking.purpose, coalesce(booking.note, booking.hint),
                    (SELECT concat_ws(' ', t.name, c.name) FROM category c LEFT JOIN category t ON t.id = c.parent_id WHERE c.id = booking.category_id))),
               fold(w.value)))"
    );
    Ok(db.execute(&sql, [id])?)
}

pub fn remove(db: &Connection, id: Id) -> Result {
    let id = find(db, &id.to_string())?;
    let hides =
        "SELECT made_by <> (SELECT person_id FROM temp.me) AND EXISTS (SELECT 1 FROM booking WHERE project_id = project.id AND account_id NOT IN temp.visible)
                 FROM project WHERE id = ?";
    if db.query_row(hides, [id], |r| r.get(0))? {
        return Err(Error::Invalid("project_hidden"));
    }
    db.execute("DELETE FROM project WHERE id = ?", [id])?;
    Ok(())
}

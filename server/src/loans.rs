use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::contracts;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::payee::Payee;

/// `rate` is the interest of a year in percent, `pay` the first monthly
/// payment, `from` its month. What is left follows from these.
#[derive(Serialize, Deserialize)]
pub struct Loan {
    id: Option<Id>,
    name: String,
    art: String,
    sum: i64,
    rate: f64,
    pay: i64,
    from: String,
    extras: Vec<Extra>,
}

#[derive(Serialize, Deserialize)]
struct Extra {
    day: String,
    amount: i64,
    mode: String,
}

/// What a loan comes to at present, which the client works out. A loan that is
/// paid off has none.
#[derive(Deserialize)]
pub struct Now {
    pay: i64,
    end: String,
}

const SEEN: &str = "SELECT * FROM loan WHERE contract_id IN (SELECT id FROM temp.seen_contract) OR (SELECT owner FROM temp.me)";

pub fn list(db: &Connection) -> Result<Vec<Loan>> {
    let mut read = db.prepare(&format!("SELECT id, name, art, sum, rate, pay, since, extras FROM ({SEEN}) ORDER BY id"))?;
    let mut rows = read.query([])?;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let extras: String = r.get(7)?;
        list.push(Loan {
            id: r.get(0)?,
            name: r.get(1)?,
            art: r.get(2)?,
            sum: r.get(3)?,
            rate: r.get(4)?,
            pay: r.get(5)?,
            from: r.get(6)?,
            extras: serde_json::from_str(&extras)?,
        });
    }
    Ok(list)
}

fn must_see(db: &Connection, id: Id) -> Result {
    if db.query_row(&format!("SELECT ? IN (SELECT id FROM ({SEEN}))"), [id], |r| r.get(0))? { Ok(()) } else { Err(Error::NotFound) }
}

/// Saves a loan and keeps the contract that pays it in step.
pub fn put(db: &Connection, loan: Loan, now: Option<Now>) -> Result<Id> {
    let name = loan.name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    let id = match loan.id {
        Some(id) => {
            must_see(db, id)?;
            id
        }
        None => {
            db.execute("INSERT INTO loan (name, art, sum, rate, pay, since) VALUES ('', '', 0, 0, 0, '')", [])?;
            Id(db.last_insert_rowid())
        }
    };
    let contract: Option<i64> = db.query_row("SELECT contract_id FROM loan WHERE id = ?", [id], |r| r.get(0))?;
    let contract = match now {
        Some(now) => Some(pays(db, contract, name, &loan.from, &now)?),
        None => {
            drop_contract(db, contract)?;
            None
        }
    };
    db.execute(
        "UPDATE loan SET contract_id = ?, name = ?, art = ?, sum = ?, rate = ?, pay = ?, since = ?, extras = ? WHERE id = ?",
        params![contract, name, loan.art, loan.sum, loan.rate, loan.pay, loan.from, serde_json::to_string(&loan.extras)?, id],
    )?;
    Ok(id)
}

fn pays(db: &Connection, contract: Option<i64>, name: &str, from: &str, now: &Now) -> Result<i64> {
    // The payments may be known as a contract already.
    let known = match contract {
        None => db.query_row("SELECT id FROM temp.seen_contract WHERE fold(name) = fold(?)", [name], |r| r.get(0)).optional()?,
        known => known,
    };
    contracts::free(db, name, known)?;
    let id = match known {
        Some(id) => id,
        None => {
            let id = contracts::add(db, name, &Payee::of(name, "").key)?;
            db.execute("UPDATE contract SET category_id = (SELECT id FROM category WHERE art = 'kredit' AND parent_id IS NULL) WHERE id = ?", [id])?;
            id
        }
    };
    db.execute("UPDATE contract SET name = ?, amount = ?, since = ?, until = ? WHERE id = ?", params![name, now.pay, from, now.end, id])?;
    Ok(id)
}

fn drop_contract(db: &Connection, contract: Option<i64>) -> Result {
    db.execute("DELETE FROM contract WHERE id = ?", [contract])?;
    Ok(())
}

pub fn remove(db: &Connection, id: Id) -> Result {
    must_see(db, id)?;
    let contract = db.query_row("DELETE FROM loan WHERE id = ? RETURNING contract_id", [id], |r| r.get(0))?;
    drop_contract(db, contract)
}

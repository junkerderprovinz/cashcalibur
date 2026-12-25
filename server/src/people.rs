use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::app::App;
use crate::auth::{self, Who};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::ki::look;
use crate::{secrets, settings};

/// The secret that holds the key of the assistant's service.
pub const KI_KEY: &str = "ki_key";

pub fn prefs(db: &Connection, who: &Who) -> Result<BTreeMap<String, Value>> {
    let mut read = db.prepare("SELECT key, value FROM pref WHERE person_id = ?")?;
    let mut rows = read.query([who.person])?;
    let mut prefs = BTreeMap::new();
    while let Some(r) = rows.next()? {
        prefs.insert(r.get(0)?, serde_json::from_str(&r.get::<_, String>(1)?)?);
    }
    Ok(prefs)
}

pub fn prefer(db: &Connection, who: &Who, patch: Map<String, Value>) -> Result {
    for (key, value) in patch {
        if value.is_null() {
            db.execute("DELETE FROM pref WHERE person_id = ? AND key = ?", params![who.person, key])?;
        } else {
            db.execute("INSERT OR REPLACE INTO pref VALUES (?, ?, ?)", params![who.person, key, value.to_string()])?;
        }
    }
    Ok(())
}

/// How the assistant is set up. The key stays here, a client only learns
/// whether there is one, and only the owner learns where the service is.
pub fn ki(db: &Connection, who: &Who) -> Result<Map<String, Value>> {
    let mut ki: Map<String, Value> = settings::read(db, "ki")?.unwrap_or_default();
    if who.owner {
        ki.insert("hasKey".into(), db.query_row("SELECT EXISTS (SELECT 1 FROM secret WHERE key = ?)", [KI_KEY], |r| r.get::<_, bool>(0))?.into());
    } else {
        ki.remove("address");
        ki.remove("model");
    }
    Ok(ki)
}

pub fn set_ki(app: &App, db: &Connection, who: &Who, mut patch: Map<String, Value>) -> Result {
    who.must_own()?;
    let before = ki(db, who)?;
    let moved = ["service", "address"].iter().any(|k| patch.get(*k).is_some_and(|new| Some(new) != before.get(*k)));
    match patch.remove("key") {
        Some(Value::String(key)) if !key.is_empty() => app.vault.write(db, KI_KEY, &key)?,
        Some(_) => secrets::forget(db, KI_KEY)?,
        // The key of one service is nothing for another.
        None if moved => secrets::forget(db, KI_KEY)?,
        None => {}
    }
    look::again(db, &before, &patch)?;
    merge(db, "ki", patch)
}

pub fn merge(db: &Connection, key: &str, patch: Map<String, Value>) -> Result {
    let mut all: Map<String, Value> = settings::read(db, key)?.unwrap_or_default();
    all.extend(patch);
    settings::write(db, key, &all)
}

#[derive(Serialize)]
pub struct Partner {
    name: String,
    sees: Vec<Id>,
    /// Whether the invitation was accepted.
    joined: bool,
}

pub fn partner(db: &Connection, who: &Who) -> Result<Option<Partner>> {
    if !who.owner {
        return Ok(None);
    }
    let sql = "SELECT id, name, password IS NOT NULL FROM person WHERE NOT owner";
    let Some((id, name, joined)) = db.query_row(sql, [], |r| Ok((r.get::<_, Id>(0)?, r.get(1)?, r.get(2)?))).optional()? else { return Ok(None) };
    let mut sees = db.prepare("SELECT account_id FROM sees WHERE person_id = ? ORDER BY account_id")?;
    let sees = sees.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(Some(Partner { name, sees, joined }))
}

fn partner_id(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT id FROM person WHERE NOT owner", [], |r| r.get(0))?)
}

/// Invites the second person and returns the code for their link.
pub fn invite(db: &Connection, who: &Who, name: &str, sees: &[Id], today: Date) -> Result<String> {
    who.must_own()?;
    if name.trim().is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    if partner(db, who)?.is_some() {
        return Err(Error::Invalid("already_two"));
    }
    db.execute("INSERT INTO person (name) VALUES (?)", [name.trim()])?;
    let id = db.last_insert_rowid();
    let code = auth::invite(db, id, today)?;
    share(db, who, sees)?;
    Ok(code)
}

/// A new code for somebody who lost the first one, or forgot the password.
pub fn invite_again(db: &Connection, who: &Who, today: Date) -> Result<String> {
    who.must_own()?;
    auth::invite(db, partner_id(db)?, today)
}

/// Picks the accounts the second person sees. Their devices start over, since
/// the past of an account comes and goes with it.
pub fn share(db: &Connection, who: &Who, sees: &[Id]) -> Result {
    who.must_own()?;
    let id = partner_id(db)?;
    db.execute("DELETE FROM sees WHERE person_id = ?", [id])?;
    for account in sees {
        db.execute("INSERT OR IGNORE INTO sees SELECT ?, id FROM account WHERE id = ?", params![id, account])?;
    }
    db.execute("UPDATE person SET fresh_from = (SELECT rev FROM clock) WHERE id = ?", [id])?;
    Ok(())
}

/// Has everybody start over who saw the account that bookings have left but does
/// not see the one they went to.
pub fn start_over(db: &Connection, left: Id, to: Id) -> Result {
    db.execute(
        "UPDATE person SET fresh_from = (SELECT rev FROM clock)
         WHERE id IN (SELECT person_id FROM sees WHERE account_id = ?) AND id NOT IN (SELECT person_id FROM sees WHERE account_id = ?)",
        [left, to],
    )?;
    Ok(())
}

pub fn drop_partner(db: &Connection, who: &Who) -> Result {
    who.must_own()?;
    db.execute("DELETE FROM person WHERE NOT owner", [])?;
    Ok(())
}

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::app::{App, show_accounts};
use crate::auth::{self, Who};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::ki::look;
use crate::{accounts, goals, pot, rates, secrets, settings};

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
/// whether there is one, and only the owner learns where the service is. For
/// everybody else it is on once they have switched it on for themselves.
pub fn ki(db: &Connection, who: &Who) -> Result<Map<String, Value>> {
    let mut ki: Map<String, Value> = settings::read(db, "ki")?.unwrap_or_default();
    if who.owner {
        ki.insert("hasKey".into(), db.query_row("SELECT EXISTS (SELECT 1 FROM secret WHERE key = ?)", [KI_KEY], |r| r.get::<_, bool>(0))?.into());
    } else {
        ki.remove("address");
        ki.remove("model");
        let offered = ki.get("on") == Some(&Value::Bool(true));
        let assisted: bool = db.query_row("SELECT assisted FROM person WHERE id = ?", [who.person], |r| r.get(0))?;
        ki.insert("offered".into(), offered.into());
        ki.insert("on".into(), (offered && assisted).into());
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
pub struct Person {
    id: Id,
    name: String,
    owner: bool,
    /// Whether the invitation was accepted.
    joined: bool,
}

pub fn everybody(db: &Connection) -> Result<Vec<Person>> {
    let mut read = db.prepare("SELECT id, name, owner, owner OR password IS NOT NULL FROM person ORDER BY id")?;
    let list = read.query_map([], |r| Ok(Person { id: r.get(0)?, name: r.get(1)?, owner: r.get(2)?, joined: r.get(3)? }))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

#[derive(Serialize)]
pub struct Invited {
    id: Id,
    /// For the link.
    code: String,
}

/// Invites somebody, who sees these accounts of the owner from the start.
pub fn invite(db: &Connection, who: &Who, name: &str, sees: &[Id], today: Date) -> Result<Invited> {
    who.must_own()?;
    db.execute("INSERT INTO person (name) VALUES (?)", [given(name)?])?;
    let id = Id(db.last_insert_rowid());
    let code = auth::invite(db, id.0, today)?;
    for account in sees {
        accounts::must_hold(db, *account)?;
        db.execute("INSERT OR IGNORE INTO sees VALUES (?, ?)", params![id, account])?;
    }
    Ok(Invited { id, code })
}

fn given(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() { Err(Error::Invalid("name_missing")) } else { Ok(name) }
}

pub fn call_me(db: &Connection, who: &Who, name: &str) -> Result {
    db.execute("UPDATE person SET name = ? WHERE id = ?", params![given(name)?, who.person])?;
    Ok(())
}

/// Lets the assistant know of the accounts this person holds, or not. The owner
/// switches the whole assistant instead.
pub fn assist(db: &Connection, who: &Who, on: bool) -> Result {
    if db.execute("UPDATE person SET assisted = ? WHERE id = ? AND NOT owner", params![on, who.person])? == 0 { Err(Error::NotFound) } else { Ok(()) }
}

fn must_be_invited(db: &Connection, person: Id) -> Result {
    Ok(db.query_row("SELECT 1 FROM person WHERE id = ? AND NOT owner", [person], |_| Ok(()))?)
}

/// A new code for somebody who lost the first one, or forgot the password.
pub fn invite_again(db: &Connection, who: &Who, person: Id, today: Date) -> Result<String> {
    who.must_own()?;
    must_be_invited(db, person)?;
    auth::invite(db, person.0, today)
}

/// Shares an account with just these people. The devices of those who come or go
/// start over, since the past of the account comes and goes with it.
pub fn share(db: &Connection, account: Id, with: &[Id]) -> Result {
    accounts::must_hold(db, account)?;
    let others = "SELECT count(*) FROM person WHERE id = ? AND id <> (SELECT person_id FROM temp.me)";
    for person in with {
        if db.query_row(others, [person], |r| r.get::<_, i64>(0))? == 0 {
            return Err(Error::NotFound);
        }
    }
    let with = serde_json::to_string(&with.iter().map(|p| p.0).collect::<Vec<_>>())?;
    db.execute(
        "UPDATE person SET fresh_from = (SELECT rev FROM clock)
         WHERE (id IN (SELECT value FROM json_each(?1))) <> (id IN (SELECT person_id FROM sees WHERE account_id = ?2))",
        params![with, account],
    )?;
    db.execute("DELETE FROM sees WHERE account_id = ?", [account])?;
    db.execute("INSERT OR IGNORE INTO sees SELECT value, ?2 FROM json_each(?1)", params![with, account])?;
    Ok(())
}

/// Has everybody start over who saw the account that bookings have left but does
/// not see the one they went to.
pub fn start_over(db: &Connection, left: Id, to: Option<Id>) -> Result {
    db.execute(
        "UPDATE person SET fresh_from = (SELECT rev FROM clock)
         WHERE id IN (SELECT person_id FROM temp.reach WHERE account_id = ?) AND id NOT IN (SELECT person_id FROM temp.reach WHERE account_id = ?)",
        params![left, to],
    )?;
    Ok(())
}

/// Takes somebody out with all accounts they hold. What they made that is about
/// bookings of somebody else goes on as theirs.
pub fn drop_person(db: &Connection, who: &Who, person: Id) -> Result {
    who.must_own()?;
    must_be_invited(db, person)?;
    pot::leave(db, person)?;
    let mut read = db.prepare("SELECT id FROM account WHERE holder = ?")?;
    for account in read.query_map([person], |r| r.get(0))?.collect::<rusqlite::Result<Vec<Id>>>()? {
        start_over(db, account, None)?;
        goals::forget_feeds(db, account)?;
    }
    for table in ["contract", "project"] {
        db.execute(
            &format!(
                "UPDATE {table} SET made_by = h.holder
                 FROM (SELECT b.{table}_id AS id, a.holder, max(b.day) FROM booking b JOIN account a ON a.id = b.account_id WHERE a.holder <> ?1 GROUP BY 1) h
                 WHERE h.id = {table}.id AND made_by = ?1"
            ),
            [person],
        )?;
    }
    db.execute(
        "UPDATE contract SET made_by = l.made_by FROM loan l WHERE l.contract_id = contract.id AND contract.made_by = ?1 AND l.made_by <> ?1",
        [person],
    )?;
    db.execute("UPDATE loan SET made_by = c.made_by FROM contract c WHERE c.id = loan.contract_id AND loan.made_by = ?1", [person])?;
    db.execute(
        "UPDATE rule SET made_by = h.holder
         FROM (SELECT w.rule_id, a.holder FROM rule_word w JOIN booking b ON holds(fold(b.name), w.key) JOIN account a ON a.id = b.account_id
               WHERE a.holder <> ?1 AND a.id IN (SELECT account_id FROM sees WHERE person_id = ?1) GROUP BY 1) h
         WHERE h.rule_id = rule.id AND made_by = ?1",
        [person],
    )?;
    for table in ["contract", "loan", "project", "rule"] {
        db.execute(&format!("DELETE FROM {table} WHERE made_by = ?"), [person])?;
    }
    db.execute("DELETE FROM person WHERE id = ?", [person])?;
    rates::unsettle(db)?;
    show_accounts(db)
}

use axum::Json;
use axum::extract::State;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;

use super::caller::Caller;
use super::password::{hint, in_turn, store, taken, too_long};
use super::refusal::{Answer, Reply};
use super::session::enter;
use super::{digest, forget_factors, password_set};
use crate::app::App;
use crate::calendar::days_later;
use crate::error::{Error, Result};
use crate::secrets::random;

const DAYS: i32 = 7;

/// Writes down an invitation and returns the code for its link.
pub fn invite(db: &Connection, person: i64, today: Date) -> Result<String> {
    if !password_set(db)? {
        return Err(Error::Invalid("password_first"));
    }
    let code = hex::encode(random::<16>()?);
    db.execute("DELETE FROM invitation WHERE person_id = ?", [person])?;
    db.execute("INSERT INTO invitation VALUES (?, ?, ?)", params![digest(&code), person, days_later(today, DAYS)])?;
    Ok(code)
}

#[derive(Deserialize)]
pub struct Accept {
    code: String,
    password: String,
}

/// Turns an invitation into access of one's own.
pub async fn accept(State(app): State<App>, caller: Caller, Json(new): Json<Accept>) -> Answer {
    if new.password.is_empty() {
        return Err(Error::Invalid("password_missing").into());
    }
    if too_long(&new.password) {
        return Err(Error::Invalid("password_too_long").into());
    }
    in_turn(&app, move |app| {
        let person = invited(app, &app.db(), &new.code)?;
        if taken(app, person, &new.password)? {
            return Err(Error::Invalid("password_taken").into());
        }
        let mut db = app.db();
        let tx = db.transaction()?;
        // It may have been taken back while the password was compared.
        invited(app, &tx, &new.code)?;
        tx.execute("DELETE FROM invitation WHERE person_id = ?", [person])?;
        // Whoever needs a new way in may have lost a device or a password.
        tx.execute("DELETE FROM push WHERE person_id = ?", [person])?;
        tx.execute("DELETE FROM session WHERE person_id = ?", [person])?;
        forget_factors(&tx, person)?;
        store(app, &tx, person, Some(&new.password))?;
        let cookies = enter(app, &tx, person, "password", &caller)?;
        tx.commit()?;
        Ok(Reply { body: hint(&new.password, json!({})), cookies })
    })
    .await
}

fn invited(app: &App, db: &Connection, code: &str) -> Result<i64> {
    let sql = "SELECT person_id FROM invitation WHERE code_hash = ? AND until >= ?";
    let person = db.query_row(sql, params![digest(code), app.today()], |r| r.get(0)).optional()?;
    person.ok_or(Error::Invalid("invitation_gone"))
}

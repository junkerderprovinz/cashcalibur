use axum::extract::State;
use axum::http::StatusCode;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;

use super::caller::Caller;
use super::code;
use super::refusal::{Answer, Body, Refusal, refuse};
use super::session::{Found, find};
use super::{OWNER, password_set};
use crate::app::App;
use crate::error::Result;
use crate::keybox;
use crate::settings;

/// The setting that says whether a change that wants a fresh sign-in may ask
/// for the password instead.
pub const ASK: &str = "ask_password";

pub fn asks(db: &Connection) -> Result<bool> {
    Ok(settings::read(db, ASK)?.unwrap_or(true))
}

/// Whoever is there, in an app without a password as well.
fn anybody(app: &App, db: &Connection, caller: &Caller) -> Result<Found, Refusal> {
    match find(app, db, caller)? {
        Some(found) => Ok(found),
        None => refuse(StatusCode::UNAUTHORIZED, "signInFirst"),
    }
}

pub async fn show(State(app): State<App>, caller: Caller) -> Answer {
    let of_the_key = keybox::codes_left(&app).await? as i64;
    let db = app.db();
    let Found { who, session } = anybody(&app, &db, &caller)?;
    let me = match session {
        Some(session) if password_set(&db)? => {
            let mut me = who.visitor(&session.via);
            me["owner"] = json!(who.owner);
            me["password"] = json!(true);
            me["twoFactor"] = json!(code::is_on(&db, who.person)?);
            me["recoveryLeft"] = json!(code::left(&db, who.person)? + if who.owner { of_the_key } else { 0 });
            me["fresh"] = json!(session.fresh);
            me["askPassword"] = json!(asks(&db)?);
            me
        }
        _ => json!({
            "role": "admin", "via": "open", "owner": false, "password": false, "twoFactor": false, "recoveryLeft": 0, "fresh": true, "askPassword": false,
        }),
    };
    Ok(me.into())
}

fn owner(app: &App, db: &Connection, caller: &Caller) -> Result<Found, Refusal> {
    let found = anybody(app, db, caller)?;
    if found.who.person == OWNER { Ok(found) } else { refuse(StatusCode::FORBIDDEN, "forbidden") }
}

pub async fn settings(State(app): State<App>, caller: Caller) -> Answer {
    let db = app.db();
    owner(&app, &db, &caller)?;
    Ok(json!({ "askPassword": asks(&db)? }).into())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    ask_password: Option<bool>,
}

pub async fn set(State(app): State<App>, caller: Caller, Body(patch): Body<Patch>) -> Answer {
    let db = app.db();
    let found = owner(&app, &db, &caller)?;
    if let Some(ask) = patch.ask_password {
        if ask && !asks(&db)? {
            // The password would stand in for the sign-in from then on.
            found.must_be_fresh(&db)?;
        }
        settings::write(&db, ASK, &ask)?;
    }
    Ok(json!({ "askPassword": asks(&db)? }).into())
}

use aws_lc_rs::constant_time::verify_slices_are_equal;
use axum::extract::State;
use axum::http::StatusCode;
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::json;
use tokio::time::{Duration, Instant, sleep_until};

use super::caller::{Caller, Cookie};
use super::limits::Key;
use super::password::{self, ADVISED, wait};
use super::refusal::{Answer, Body, Refusal, Reply, refuse};
use super::session::{enter, find};
use super::turn::{Place, in_turn, outlast};
use super::{OWNER, Who, code, digest, passkeys, password_set};
use crate::app::App;
use crate::error::Result;
use crate::keybox;

/// The password was right and the code is still missing. Holds the person and
/// which password it was, so that a new one ends the wait.
const STEP: Cookie = Cookie { name: "cashcalibur-step", path: "/api/signin/v1/login", seconds: 5 * 60 };

/// A wrong password is answered after this time, since a faster answer would tell
/// how many people it was compared with.
const WRONG: Duration = Duration::from_millis(500);

pub async fn options(State(app): State<App>, caller: Caller) -> Answer {
    let db = app.db();
    let locked = password_set(&db)?;
    let signed_in = locked && find(&app, &db, &caller)?.is_some();
    let passkeys = locked && passkeys::any_here(&db, &caller)?;
    Ok(json!({ "open": !locked, "owner": true, "minPassword": ADVISED, "signedIn": signed_in, "passkeys": passkeys, "services": [] }).into())
}

/// Signing in makes no sense while everybody is in.
pub fn must_be_locked(db: &Connection) -> Result<(), Refusal> {
    if password_set(db)? { Ok(()) } else { refuse(StatusCode::CONFLICT, "setPasswordFirst") }
}

/// Signs somebody in and says who it is.
pub fn welcome(app: &App, db: &Connection, person: i64, via: &str, caller: &Caller) -> Answer {
    let cookies = enter(app, db, person, via, caller)?;
    Ok(Reply { body: json!({ "visitor": Who::of(db, person)?.visitor(via) }), cookies })
}

/// Whose count a wrong password goes to.
pub fn trying(app: &App, caller: &Caller) -> Result<Vec<Key>> {
    Ok(match caller.known(app, &app.db())? {
        Some(person) => vec![Key::Known(person)],
        None => vec![Key::address(caller.origin), Key::Strangers],
    })
}

#[derive(Deserialize)]
pub struct Login {
    #[serde(default)]
    password: String,
}

/// The password alone tells who is signing in.
pub async fn login(State(app): State<App>, caller: Caller, Body(given): Body<Login>) -> Answer {
    must_be_locked(&app.db())?;
    let asked = Instant::now();
    let place = Place::find(&app, &caller)?;
    outlast(&app, &trying(&app, &caller)?).await;
    let answer = in_turn(&app, place, move |app| {
        let keys = trying(app, &caller)?;
        app.door.limits.check(&keys)?;
        let people = {
            let db = app.db();
            let mut read = db.prepare("SELECT id, password FROM person WHERE password IS NOT NULL ORDER BY id")?;
            read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(i64, String)>>>()?
        };
        let Some((person, hash)) = people.into_iter().find(|(_, hash)| password::matches(&given.password, hash)) else {
            app.door.limits.count(&keys);
            return refuse(StatusCode::UNAUTHORIZED, "wrongPassword");
        };
        if person == OWNER {
            wait(keybox::password_used(app, &given.password));
        }
        let db = app.db();
        // The owner may have dropped the other person in the meantime.
        if hash_of(&db, person)?.as_ref() != Some(&hash) {
            return refuse(StatusCode::UNAUTHORIZED, "wrongPassword");
        }
        if code::is_on(&db, person)? {
            let cookie = STEP.seal(app, &caller, &(person, digest(&hash)))?;
            return Ok(Reply { body: json!({ "step": "code" }), cookies: vec![cookie] });
        }
        welcome(app, &db, person, "password", &caller)
    })
    .await;
    if matches!(answer, Err(Refusal::Code(StatusCode::UNAUTHORIZED, _))) {
        sleep_until(asked + WRONG).await;
    }
    answer
}

pub fn hash_of(db: &Connection, person: i64) -> Result<Option<String>> {
    Ok(db.query_row("SELECT password FROM person WHERE id = ?", [person], |r| r.get(0)).optional()?.flatten())
}

pub async fn with_code(State(app): State<App>, caller: Caller, Body(given): Body<code::Code>) -> Answer {
    must_be_locked(&app.db())?;
    let Some((person, hash)) = STEP.open::<(i64, Vec<u8>)>(&app, &caller) else { return refuse(StatusCode::UNAUTHORIZED, "stepExpired") };
    let must_be_halfway = |db: &Connection| {
        let same = hash_of(db, person)?.is_some_and(|h| verify_slices_are_equal(&digest(&h), &hash).is_ok());
        if same && code::is_on(db, person)? { Ok(()) } else { refuse(StatusCode::UNAUTHORIZED, "stepExpired") }
    };
    must_be_halfway(&app.db())?;
    let proven = code::opens_key_in_turn(&app, &caller, person, &given.code).await?;
    let mut db = app.db();
    let tx = db.transaction()?;
    must_be_halfway(&tx)?;
    if !proven {
        code::must_have(&app, &tx, person, &caller, &given.code)?;
    }
    let mut reply = welcome(&app, &tx, person, "password", &caller)?;
    tx.commit()?;
    reply.cookies.push(STEP.clear(&caller));
    Ok(reply)
}

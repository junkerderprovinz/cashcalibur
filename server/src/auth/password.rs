use std::time::Duration;

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum::extract::State;
use axum::http::StatusCode;
use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::runtime::Handle;

use super::caller::Caller;
use super::limits::Key;
use super::login::welcome;
use super::refusal::{Answer, Body, Refusal, Reply, refuse};
use super::session::{Found, Member, find, known_to};
use super::turn::{Place, in_turn};
use super::{OWNER, forget_factors, me, password_set};
use crate::app::App;
use crate::backups;
use crate::error::Result;
use crate::keybox;

const LONGEST: usize = 1024;
/// A shorter one is taken with a hint.
pub const ADVISED: usize = 12;
/// How long a sign-in waits for the ones before it.
const PATIENCE: Duration = Duration::from_secs(5);

/// Runs work that checks passwords, one at a time and beside the other
/// requests. It keeps its turn even if the caller hangs up.
pub async fn in_turn<T: Send + 'static>(app: &App, work: impl FnOnce(&App) -> Result<T, Refusal> + Send + 'static) -> Result<T, Refusal> {
    let turn = tokio::time::timeout(PATIENCE, app.sign_in_turn.clone().lock_owned()).await.map_err(|_| Refusal::Throttled(PATIENCE))?;
    let app = app.clone();
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        work(&app)
    })
    .await?
}

/// Whether a password is too long to be taken.
pub fn too_long(password: &str) -> bool {
    password.chars().count() > LONGEST
}

pub fn check(password: &str) -> Result<(), Refusal> {
    match password {
        "" => refuse(StatusCode::BAD_REQUEST, "passwordMissing"),
        long if too_long(long) => refuse(StatusCode::BAD_REQUEST, "passwordLong"),
        _ => Ok(()),
    }
}

/// Adds to the answer that a password is short.
pub fn hint(password: &str, mut answer: Value) -> Value {
    if password.chars().count() < ADVISED {
        answer["short"] = json!(true);
    }
    answer
}

pub fn matches(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
}

/// Two people with the same password could not be told apart.
pub fn taken(app: &App, person: i64, password: &str) -> Result<bool, Refusal> {
    let others = {
        let db = app.db();
        let mut read = db.prepare("SELECT password FROM person WHERE password IS NOT NULL AND id <> ?")?;
        read.query_map([person], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?
    };
    if others.is_empty() {
        return Ok(false);
    }
    app.door.limits.check(&[Key::Choosing(person)])?;
    app.door.limits.count(&[Key::Choosing(person)]);
    Ok(others.iter().any(|hash| matches(password, hash)))
}

/// Writes a new password down together with everything else that changes. The
/// password opens the key before it counts, so a crash locks nobody out.
pub fn store<T>(app: &App, person: i64, password: &str, change: impl FnOnce(&Connection) -> Result<T, Refusal>) -> Result<T, Refusal> {
    let hash = Argon2::default().hash_password(password.as_bytes()).map_err(|e| anyhow::anyhow!("hash the password: {e}"))?.to_string();
    let backups_key = if person == OWNER { Some(backups::Key::new(password)?) } else { None };
    wait(keybox::password_coming(app, person, password))?;
    let write = || {
        let mut db = app.db();
        let tx = db.transaction()?;
        tx.execute("UPDATE person SET password = ? WHERE id = ?", params![hash, person])?;
        if let Some(key) = &backups_key {
            backups::lock_with(app, &tx, Some(key))?;
        }
        let done = change(&tx)?;
        tx.commit()?;
        Ok(done)
    };
    let done = write();
    match done {
        Ok(_) => wait(keybox::password_used(app, person, password)),
        Err(_) => wait(keybox::password_gone(app)),
    }
    done
}

/// Lets work in turn wait for the key, which must not happen while it holds the
/// database.
pub fn wait<T>(work: impl Future<Output = T>) -> T {
    Handle::current().block_on(work)
}

/// Asks a signed-in person for the own password again.
fn ask_again(app: &App, member: &Member, password: &str) -> Result<(), Refusal> {
    let key = [Key::Person(member.who.person)];
    app.door.limits.check(&key)?;
    let hash: String = app.db().query_row("SELECT coalesce(password, '') FROM person WHERE id = ?", [member.who.person], |r| r.get(0))?;
    if matches(password, &hash) {
        return Ok(());
    }
    app.door.limits.count(&key);
    refuse(StatusCode::UNAUTHORIZED, "wrongPassword")
}

#[derive(Deserialize)]
pub struct NewPassword {
    #[serde(default)]
    current: String,
    #[serde(default)]
    next: String,
}

pub async fn put(State(app): State<App>, caller: Caller, Body(new): Body<NewPassword>) -> Answer {
    check(&new.next)?;
    in_turn(&app, move |app| {
        let (found, locked) = {
            let db = app.db();
            (find(app, &db, &caller)?, password_set(&db)?)
        };
        match found {
            Some(Found { who, session: Some(session) }) if locked => change(app, &Member { who, session, caller }, &new),
            Some(_) => set_first(app, &caller, &new.next),
            None => refuse(StatusCode::UNAUTHORIZED, "signInFirst"),
        }
    })
    .await
}

fn set_first(app: &App, caller: &Caller, password: &str) -> Answer {
    let reply = store(app, OWNER, password, |tx| {
        // A device from the time without a password has to sign in like the rest.
        tx.execute("DELETE FROM session WHERE token_hash IS NOT ?", [caller.session()])?;
        tx.execute("DELETE FROM push WHERE session IS NULL", [])?;
        let mut reply = welcome(app, tx, OWNER, "password", caller)?;
        reply.body = hint(password, reply.body);
        Ok(reply)
    })?;
    backups::seal_kept(app);
    Ok(reply)
}

fn change(app: &App, member: &Member, new: &NewPassword) -> Answer {
    ask_again(app, member, &new.current)?;
    if taken(app, member.who.person, &new.next)? {
        return refuse(StatusCode::CONFLICT, "passwordTaken");
    }
    member.must_still_be_in(&app.db())?;
    store(app, member.who.person, &new.next, |tx| {
        if me::asks(tx)? {
            member.prove(tx)?;
        }
        let (cookie, _) = member.end_others(app, tx)?;
        if member.who.owner {
            // Whoever knew the old password may have copied the link.
            tx.execute("DELETE FROM invitation", [])?;
        }
        Ok(Reply { body: hint(&new.next, json!({})), cookies: vec![cookie, known_to(app, tx, member.who.person, &member.caller)?] })
    })
}

#[derive(Deserialize)]
pub struct Current {
    #[serde(default)]
    current: String,
}

/// Takes the owner's password away, and with it every other way to sign in.
pub async fn remove(State(app): State<App>, member: Member, Body(given): Body<Current>) -> Answer {
    if !member.who.owner {
        return refuse(StatusCode::FORBIDDEN, "notOwner");
    }
    in_turn(&app, move |app| {
        ask_again(app, &member, &given.current)?;
        let reply = open_up(app, &member)?;
        wait(keybox::password_gone(app));
        Ok(reply)
    })
    .await
}

fn open_up(app: &App, member: &Member) -> Answer {
    let mut db = app.db();
    let tx = db.transaction()?;
    if tx.query_row("SELECT EXISTS (SELECT 1 FROM person WHERE NOT owner)", [], |r| r.get(0))? {
        // Without a password the owner's view would be open to the other person.
        return refuse(StatusCode::CONFLICT, "passwordNeeded");
    }
    if !me::asks(&tx)? {
        member.session.must_be_fresh(&tx)?;
    }
    let (cookie, _) = member.end_others(app, &tx)?;
    forget_factors(&tx, OWNER)?;
    tx.execute("UPDATE person SET password = NULL WHERE id = ?", [OWNER])?;
    backups::lock_with(app, &tx, None)?;
    tx.commit()?;
    Ok(Reply { body: json!({}), cookies: vec![cookie] })
}

#[derive(Deserialize)]
pub struct Password {
    #[serde(default)]
    password: String,
}

/// Makes an old sign-in count as one from this moment.
pub async fn confirm(State(app): State<App>, member: Member, Body(given): Body<Password>) -> Answer {
    if !me::asks(&app.db())? {
        return refuse(StatusCode::CONFLICT, "confirmOff");
    }
    in_turn(&app, move |app| {
        ask_again(app, &member, &given.password)?;
        let mut db = app.db();
        let tx = db.transaction()?;
        member.prove(&tx)?;
        let cookie = member.renewed(app, &tx)?;
        tx.commit()?;
        Ok(Reply { body: json!({}), cookies: vec![cookie] })
    })
    .await
}

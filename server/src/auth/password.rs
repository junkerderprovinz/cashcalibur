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
use super::{OWNER, code, forget_factors, me, passkeys, password_set};
use crate::app::App;
use crate::backups;
use crate::error::Result;
use crate::keybox;

const LONGEST: usize = 1024;
/// A shorter one is taken with a hint.
pub const ADVISED: usize = 12;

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

/// Two people with the same password could not be told apart. The try counts
/// for the key.
pub fn taken(app: &App, person: i64, password: &str, key: Key) -> Result<bool, Refusal> {
    let others = {
        let db = app.db();
        let mut read = db.prepare("SELECT password FROM person WHERE password IS NOT NULL AND id <> ?")?;
        read.query_map([person], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?
    };
    if others.is_empty() {
        return Ok(false);
    }
    let key = [key];
    app.door.limits.check(&key)?;
    app.door.limits.count(&key);
    Ok(others.iter().any(|hash| matches(password, hash)))
}

/// Writes a new password down together with everything else that changes. That of
/// the owner opens the key before it counts, so a crash locks nobody out.
pub fn store<T>(app: &App, person: i64, password: &str, change: impl FnOnce(&Connection) -> Result<T, Refusal>) -> Result<T, Refusal> {
    let hash = Argon2::default().hash_password(password.as_bytes()).map_err(|e| anyhow::anyhow!("hash the password: {e}"))?.to_string();
    let (backups_key, coming) =
        if person == OWNER { (Some(backups::Key::new(password)?), Some(wait(keybox::password_coming(app, password))?)) } else { (None, None) };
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
    if let Some(coming) = coming {
        match done {
            Ok(_) => wait(keybox::password_used(app, password)),
            Err(_) => wait(keybox::password_refused(app, coming)),
        }
    }
    done
}

/// Lets work in turn wait for the key, which must not happen while it holds the
/// database.
pub fn wait<T>(work: impl Future<Output = T>) -> T {
    Handle::current().block_on(work)
}

/// Asks a signed-in person for the own password again.
pub fn must_know(app: &App, person: i64, password: &str) -> Result<(), Refusal> {
    let key = [Key::Person(person)];
    app.door.limits.check(&key)?;
    let hash: String = app.db().query_row("SELECT coalesce(password, '') FROM person WHERE id = ?", [person], |r| r.get(0))?;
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
    in_turn(&app, Place::find(&app, &caller)?, move |app| {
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
    must_know(app, member.who.person, &new.current)?;
    if taken(app, member.who.person, &new.next, Key::Choosing(member.who.person))? {
        return refuse(StatusCode::CONFLICT, "passwordTaken");
    }
    member.must_still_be_in(&app.db())?;
    store(app, member.who.person, &new.next, |tx| {
        // The current password alone does not make up for the code.
        if me::asks(tx)? && !code::is_on(tx, member.who.person)? {
            member.prove(tx)?;
        }
        let (cookie, _) = member.end_others(app, tx)?;
        // Whoever knew the old password may have added a passkey of their own.
        passkeys::forget(tx, member.who.person)?;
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
    in_turn(&app, Place::find(&app, &member.caller)?, move |app| {
        must_know(app, member.who.person, &given.current)?;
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
    if !me::asks(&tx)? || code::is_on(&tx, OWNER)? {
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
pub struct Proof {
    #[serde(default)]
    password: String,
    /// Of the second factor, for those who have one.
    #[serde(default)]
    code: String,
}

/// Makes an old sign-in count as one from this moment.
pub async fn confirm(State(app): State<App>, member: Member, Body(given): Body<Proof>) -> Answer {
    if !me::asks(&app.db())? {
        return refuse(StatusCode::CONFLICT, "confirmOff");
    }
    in_turn(&app, Place::find(&app, &member.caller)?, move |app| {
        let person = member.who.person;
        must_know(app, person, &given.password)?;
        let asks_code = code::is_on(&app.db(), person)?;
        let proven = asks_code && code::opens_key(app, person, &given.code)?;
        let mut db = app.db();
        let tx = db.transaction()?;
        if !proven && code::is_on(&tx, person)? {
            code::must_have(app, &tx, person, &member.caller, &given.code)?;
        }
        member.prove(&tx)?;
        let cookie = member.renewed(app, &tx)?;
        tx.commit()?;
        Ok(Reply { body: json!({}), cookies: vec![cookie] })
    })
    .await
}

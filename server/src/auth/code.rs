//! The second factor: codes from an authenticator app, and recovery codes for
//! the day the phone is gone. Those of the owner are the ones that open the key
//! to the data. Invited people must not open it, so they have codes of their own.

use aws_lc_rs::constant_time::verify_slices_are_equal;
use aws_lc_rs::hmac;
use axum::extract::State;
use axum::http::StatusCode;
use data_encoding::BASE32_NOPAD;
use jiff::Timestamp;
use reqwest::Url;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;

use super::caller::{Caller, Cookie};
use super::limits::Key;
use super::refusal::{Answer, Body, Refusal, Reply, refuse};
use super::session::Member;
use super::turn::{Place, in_turn};
use super::{NAME, OWNER, crockford, typed};
use crate::app::App;
use crate::error::Result;
use crate::keybox;
use crate::secrets::random;

/// The secret that recovery codes are written down with.
pub const KEY: &str = "recovery_key";
const RECOVERY_CODES: usize = 10;
const DIGITS: usize = 6;
const STEP: i64 = 30;
/// The secret of an app that has not shown its first code yet.
const PENDING: Cookie = Cookie { name: "cashcalibur-setup", path: "/api/signin/v1/me/totp", seconds: 10 * 60 };

type Secret = [u8; 20];

pub fn is_on(db: &Connection, person: i64) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS (SELECT 1 FROM second_factor WHERE person_id = ?)", [person], |r| r.get(0))?)
}

/// How many recovery codes are left, apart from those of the key.
pub fn left(db: &Connection, person: i64) -> Result<i64> {
    Ok(db.query_row("SELECT count(*) FROM recovery_code WHERE person_id = ?", [person], |r| r.get(0))?)
}

fn number(secret: &Secret, step: i64) -> String {
    let mac = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret), &step.to_be_bytes());
    let mac = mac.as_ref();
    let from = usize::from(mac[19] & 15);
    let word = mac[from..from + 4].iter().fold(0u32, |word, b| word << 8 | u32::from(*b));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// The step of time a code belongs to. A clock may be one step off.
fn step_of(secret: &Secret, code: &str) -> Option<i64> {
    let now = Timestamp::now().as_second() / STEP;
    (now - 1..=now + 1).find(|step| verify_slices_are_equal(number(secret, *step).as_bytes(), code.as_bytes()).is_ok())
}

/// Tells recovery codes apart without keeping them.
pub fn marker(app: &App, db: &Connection) -> Result<impl Fn(&str) -> Vec<u8> + use<>> {
    let key: [u8; 32] = match app.vault.read(db, KEY)? {
        Some(key) => key,
        None => {
            let new = random()?;
            app.vault.write(db, KEY, &new)?;
            new
        }
    };
    let key = hmac::Key::new(hmac::HMAC_SHA256, &key);
    Ok(move |code: &str| hmac::sign(&key, typed(code).as_bytes()).as_ref().to_vec())
}

/// Whose count a wrong code goes to. A recovery code is too long to guess, so it
/// still gets its owner in when somebody else has used up the tries.
fn tries(app: &App, db: &Connection, person: i64, caller: &Caller, code: &str) -> Result<Vec<Key>> {
    Ok(if typed(code).len() == DIGITS { vec![Key::code(person, caller.known(app, db)?)] } else { vec![] })
}

/// Whether this is a recovery code, apart from those of the key.
pub fn has(app: &App, db: &Connection, person: i64, code: &str) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM recovery_code WHERE person_id = ? AND mac = ?)";
    Ok(db.query_row(sql, params![person, marker(app, db)?(code)], |r| r.get(0))?)
}

/// Whether a code is right, which uses it up.
pub fn spend(app: &App, db: &Connection, person: i64, code: &str) -> Result<bool> {
    let code = typed(code);
    if code.len() != DIGITS {
        return Ok(db.execute("DELETE FROM recovery_code WHERE person_id = ? AND mac = ?", params![person, marker(app, db)?(&code)])? > 0);
    }
    let sealed: Option<Vec<u8>> = db.query_row("SELECT secret FROM second_factor WHERE person_id = ?", [person], |r| r.get(0)).optional()?;
    let Some(sealed) = sealed else { return Ok(false) };
    let Some(step) = step_of(&app.vault.unseal(&sealed)?, &code) else { return Ok(false) };
    // Whoever saw the code being typed cannot use it again.
    Ok(db.execute("UPDATE second_factor SET step = ?1 WHERE person_id = ?2 AND step < ?1", params![step, person])? > 0)
}

/// Whether this is a code of the owner that opens the key to the data, which uses
/// it up. It takes a moment, so it must not wait while it holds the database.
pub fn opens_key(app: &App, person: i64, code: &str) -> Result<bool> {
    if person == OWNER { app.keybox.use_code(code) } else { Ok(false) }
}

/// The same for a request that has no turn yet.
pub async fn opens_key_in_turn(app: &App, caller: &Caller, person: i64, code: &str) -> Result<bool, Refusal> {
    if person != OWNER || !keybox::like_a_code(code) {
        return Ok(false);
    }
    let code = code.to_owned();
    in_turn(app, Place::find(app, caller)?, move |app| Ok(opens_key(app, person, &code)?)).await
}

/// Turns somebody down who has no right code. A right one is used up.
pub fn must_have(app: &App, db: &Connection, person: i64, caller: &Caller, code: &str) -> Result<(), Refusal> {
    let tries = tries(app, db, person, caller, code)?;
    app.door.limits.check(&tries)?;
    if spend(app, db, person, code)? {
        return Ok(());
    }
    app.door.limits.count(&tries);
    refuse(StatusCode::UNAUTHORIZED, "wrongCode")
}

/// Lets no code count that an app has shown so far, since it may have been used on
/// the server a backup comes from.
pub fn use_up(db: &Connection) -> Result {
    db.execute("UPDATE second_factor SET step = max(step, ?)", [Timestamp::now().as_second() / STEP])?;
    Ok(())
}

/// Replaces the recovery codes and returns the new ones, which are not
/// written down anywhere.
fn new_codes(app: &App, db: &Connection, person: i64) -> Result<Vec<String>> {
    drop_codes(db, person)?;
    let mark = marker(app, db)?;
    let mut codes = vec![];
    for _ in 0..RECOVERY_CODES {
        let code = crockford::<10>()?;
        db.execute("INSERT INTO recovery_code VALUES (?, ?)", params![person, mark(&code)])?;
        codes.push(format!("{}-{}", &code[..5], &code[5..]));
    }
    Ok(codes)
}

/// It only goes off with one of its codes, so another secret cannot take its
/// place without one either.
fn must_be_off(db: &Connection, person: i64) -> Result<(), Refusal> {
    if is_on(db, person)? { refuse(StatusCode::CONFLICT, "twoFactorOn") } else { Ok(()) }
}

pub async fn set_up(State(app): State<App>, member: Member) -> Answer {
    {
        let db = app.db();
        member.session.must_be_fresh(&db)?;
        must_be_off(&db, member.who.person)?;
    }
    let secret: Secret = random()?;
    let shown = BASE32_NOPAD.encode(&secret);
    let mut uri = Url::parse("otpauth://totp")?;
    uri.set_path(&if member.who.name.is_empty() { NAME.to_owned() } else { format!("{NAME}:{}", member.who.name) });
    uri.query_pairs_mut().append_pair("secret", &shown).append_pair("issuer", NAME);
    let cookie = PENDING.seal(&app, &member.caller, &(member.who.person, secret))?;
    Ok(Reply { body: json!({ "secret": shown, "uri": uri }), cookies: vec![cookie] })
}

#[derive(Deserialize)]
pub struct Code {
    #[serde(default)]
    pub code: String,
}

pub async fn confirm(State(app): State<App>, member: Member, Body(given): Body<Code>) -> Answer {
    let person = member.who.person;
    let pending = PENDING.open::<(i64, Secret)>(&app, &member.caller).filter(|(of, _)| *of == person);
    let Some((_, secret)) = pending else { return refuse(StatusCode::CONFLICT, "setupExpired") };
    let Some(step) = step_of(&secret, &typed(&given.code)) else { return refuse(StatusCode::UNAUTHORIZED, "wrongCode") };
    must_be_off(&app.db(), person)?;
    let shown = match person {
        OWNER if keybox::codes_left(&app).await? > 0 => Some(vec![]),
        OWNER => Some(keybox::codes(&app).await?),
        _ => None,
    };
    let mut db = app.db();
    let tx = db.transaction()?;
    must_be_off(&tx, person)?;
    let (cookie, _) = member.end_others(&app, &tx)?;
    tx.execute("INSERT INTO second_factor VALUES (?, ?, ?)", params![person, app.vault.seal(&secret)?, step])?;
    let codes = shown.map_or_else(|| new_codes(&app, &tx, person), Ok)?;
    tx.commit()?;
    Ok(Reply { body: json!({ "codes": codes }), cookies: vec![cookie, PENDING.clear(&member.caller)] })
}

pub async fn renew_codes(State(app): State<App>, member: Member) -> Answer {
    let person = member.who.person;
    let may = |db: &Connection| {
        member.session.must_be_fresh(db)?;
        if is_on(db, person)? { Ok(()) } else { refuse(StatusCode::CONFLICT, "twoFactorOff") }
    };
    may(&app.db())?;
    let shown = if person == OWNER { Some(keybox::codes(&app).await?) } else { None };
    let mut db = app.db();
    let tx = db.transaction()?;
    may(&tx)?;
    let (cookie, _) = member.end_others(&app, &tx)?;
    let codes = shown.map_or_else(|| new_codes(&app, &tx, person), Ok)?;
    tx.commit()?;
    Ok(Reply { body: json!({ "codes": codes }), cookies: vec![cookie] })
}

pub async fn turn_off(State(app): State<App>, member: Member, Body(given): Body<Code>) -> Answer {
    let person = member.who.person;
    if !is_on(&app.db(), person)? {
        return Ok(json!({}).into());
    }
    let proven = opens_key_in_turn(&app, &member.caller, person, &given.code).await?;
    let mut db = app.db();
    let tx = db.transaction()?;
    if !proven {
        must_have(&app, &tx, person, &member.caller, &given.code)?;
    }
    let (cookie, _) = member.end_others(&app, &tx)?;
    forget(&tx, person)?;
    tx.commit()?;
    Ok(Reply { body: json!({}), cookies: vec![cookie] })
}

pub fn forget(db: &Connection, person: i64) -> Result {
    db.execute("DELETE FROM second_factor WHERE person_id = ?", [person])?;
    drop_codes(db, person)
}

/// Ends the recovery codes, apart from those of the key.
pub fn drop_codes(db: &Connection, person: i64) -> Result {
    db.execute("DELETE FROM recovery_code WHERE person_id = ?", [person])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_those_of_the_standard() {
        let secret = b"12345678901234567890";
        for (second, code) in [(59, "287082"), (1_111_111_109, "081804"), (1_234_567_890, "005924"), (20_000_000_000, "353130")] {
            assert_eq!(number(secret, second / STEP), code);
        }
    }
}

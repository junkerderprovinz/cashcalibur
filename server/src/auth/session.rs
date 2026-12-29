use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use super::caller::{Caller, Cookie};
use super::login::hash_of;
use super::refusal::{Answer, Refusal, Reply, refuse};
use super::{By, Who, at_home, code, digest, me, password_set};
use crate::app::App;
use crate::error::{Error, Result};
use crate::secrets::random;

const YEAR: i64 = 365 * 24 * 60 * 60;
const SESSION: Cookie = Cookie { name: "cashcalibur", path: "/", seconds: YEAR };
/// Marks a browser somebody has signed in on before. Holds the person and which
/// password they had, so that a new one leaves nobody else a mark that counts.
const KNOWN: Cookie = Cookie { name: "cashcalibur-known", path: "/api/signin", seconds: YEAR };

/// A session counts for a year, and for 90 days without use.
const LIVE: &str = "julianday(created) > julianday('now', '-365 days') AND julianday(seen) > julianday('now', '-90 days')";

pub struct Found {
    pub who: Who,
    /// None in an app without a password, which lets everybody in.
    pub session: Option<Session>,
}

pub struct Session {
    token_hash: Vec<u8>,
    person: i64,
    pub via: String,
    /// The person has proved moments ago who they are.
    pub fresh: bool,
}

impl Session {
    /// Turns down a sensitive change unless the person signed in or gave the
    /// password in the last ten minutes, and a code with it where there is a
    /// second factor.
    pub fn must_be_fresh(&self, db: &Connection) -> Result<(), Refusal> {
        if self.fresh {
            return Ok(());
        }
        let ask_password = me::asks(db)?;
        Err(Refusal::SignInAgain { ask_password, ask_code: ask_password && code::is_on(db, self.person)? })
    }
}

impl Found {
    /// The same, where an app without a password has nothing to ask for.
    pub fn must_be_fresh(&self, db: &Connection) -> Result<(), Refusal> {
        match &self.session {
            Some(session) if password_set(db)? => session.must_be_fresh(db),
            _ => Ok(()),
        }
    }
}

/// The same for a request to a route outside the sign-in.
pub fn must_be_fresh(app: &App, caller: &Caller) -> Result<(), Refusal> {
    let db = app.db();
    find(app, &db, caller)?.ok_or(Error::SignedOut)?.must_be_fresh(&db)
}

/// Whether a request that was let in would still be.
pub fn is_in(app: &App, caller: &Caller) -> bool {
    matches!(find(app, &app.db(), caller), Ok(Some(_)))
}

pub fn find(app: &App, db: &Connection, caller: &Caller) -> Result<Option<Found>> {
    if let Some(token_hash) = caller.session() {
        let sql = format!(
            "SELECT s.person_id, p.name, p.owner, s.via, abs(julianday('now') - julianday(s.signed_at)) * 1440 < 10,
                    julianday('now') - julianday(s.seen) > 1.0 / 24
             FROM session s JOIN person p ON p.id = s.person_id WHERE s.token_hash = ? AND {LIVE}"
        );
        let read = |r: &rusqlite::Row| {
            let by = By::Session(token_hash.clone());
            let session = Session { token_hash: token_hash.clone(), person: r.get(0)?, via: r.get(3)?, fresh: r.get(4)? };
            Ok((Found { who: Who { person: r.get(0)?, name: r.get(1)?, owner: r.get(2)?, by }, session: Some(session) }, r.get(5)?))
        };
        if let Some((found, unnoted)) = db.query_row(&sql, [&token_hash], read).optional()? {
            if unnoted {
                db.execute("UPDATE session SET seen = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE token_hash = ?", [&token_hash])?;
            }
            return Ok(Some(found));
        }
    }
    if password_set(db)? {
        return Ok(None);
    }
    if at_home(app, caller) { Ok(Some(Found { who: Who { by: By::NoPassword, ..Who::owner() }, session: None })) } else { Err(Error::Invalid("host_unknown")) }
}

impl Caller {
    /// How the session of a request is written down.
    pub fn session(&self) -> Option<Vec<u8>> {
        SESSION.read(self).map(digest)
    }

    /// The person who has signed in on this browser before.
    pub fn known(&self, app: &App, db: &Connection) -> Result<Option<i64>> {
        let Some((person, password)) = KNOWN.open::<(i64, Vec<u8>)>(app, self) else { return Ok(None) };
        Ok(hash_of(db, person)?.is_some_and(|hash| digest(&hash) == password).then_some(person))
    }
}

/// The cookie that marks this browser as known to a person.
pub fn known_to(app: &App, db: &Connection, person: i64, caller: &Caller) -> Result<String> {
    KNOWN.seal(app, caller, &(person, digest(&hash_of(db, person)?.unwrap_or_default())))
}

pub fn lives(db: &Connection, token_hash: &[u8]) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS (SELECT 1 FROM session WHERE token_hash = ?)", [token_hash], |r| r.get(0))?)
}

/// Signs somebody in and returns the cookies for it. The session this browser
/// had before ends, and the page signs up for its messages again.
pub fn enter(app: &App, db: &Connection, person: i64, via: &str, caller: &Caller) -> Result<Vec<String>> {
    let (token, before) = (new_token()?, caller.session());
    let agent: String = caller.header("user-agent").unwrap_or_default().chars().take(300).collect();
    db.execute(
        "INSERT INTO session (token_hash, person_id, via, created, seen, signed_at, address, agent)
         SELECT ?, ?, ?, now, now, now, ?, ? FROM (SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now') AS now)",
        params![digest(&token), person, via, caller.address.map(|a| a.to_string()), agent],
    )?;
    db.execute("DELETE FROM session WHERE token_hash = ?", [before])?;
    app.sessions_ended();
    Ok(vec![SESSION.set(caller, &token), known_to(app, db, person, caller)?])
}

fn new_token() -> Result<String> {
    Ok(hex::encode(random::<32>()?))
}

pub fn sweep(app: &App) -> Result {
    app.db().execute(&format!("DELETE FROM session WHERE NOT ({LIVE})"), [])?;
    app.sessions_ended();
    Ok(())
}

/// Somebody with a session on a route that takes one.
pub struct Member {
    pub who: Who,
    pub session: Session,
    pub caller: Caller,
}

impl FromRequestParts<App> for Member {
    type Rejection = Refusal;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Member, Refusal> {
        let Ok(caller) = Caller::from_request_parts(parts, app).await;
        let db = app.db();
        let found = find(app, &db, &caller)?;
        if !password_set(&db)? {
            return refuse(StatusCode::CONFLICT, "setPasswordFirst");
        }
        match found {
            Some(Found { who, session: Some(session) }) => Ok(Member { who, session, caller }),
            _ => refuse(StatusCode::UNAUTHORIZED, "signInFirst"),
        }
    }
}

impl Member {
    /// The session may have ended while its request waited for its turn.
    pub fn must_still_be_in(&self, db: &Connection) -> Result<(), Refusal> {
        if lives(db, &self.session.token_hash)? { Ok(()) } else { refuse(StatusCode::UNAUTHORIZED, "signInFirst") }
    }

    /// Notes that the person has just proved again who they are. The cookie has to
    /// change with it, or a copy of it would gain from that as well.
    pub fn prove(&self, db: &Connection) -> Result {
        db.execute("UPDATE session SET signed_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE token_hash = ?", [&self.session.token_hash])?;
        Ok(())
    }

    /// Replaces the cookie of this session and returns the new one.
    pub fn renewed(&self, app: &App, db: &Connection) -> Result<String, Refusal> {
        let token = self.renew(db)?;
        app.sessions_ended();
        Ok(SESSION.set(&self.caller, &token))
    }

    fn renew(&self, db: &Connection) -> Result<String, Refusal> {
        self.must_still_be_in(db)?;
        let token = new_token()?;
        db.execute("UPDATE session SET token_hash = ? WHERE token_hash = ?", params![digest(&token), self.session.token_hash])?;
        Ok(token)
    }

    /// Ends every other session of the person, and any copy of this one's
    /// cookie with them. Returns the new cookie. A copy may have signed up for
    /// messages too, so all devices have to do that again.
    pub fn end_others(&self, app: &App, db: &Connection) -> Result<(String, usize), Refusal> {
        let token = self.renew(db)?;
        db.execute("DELETE FROM push WHERE person_id = ?", [self.who.person])?;
        let ended = db.execute("DELETE FROM session WHERE person_id = ? AND token_hash <> ?", params![self.who.person, digest(&token)])?;
        app.sessions_ended();
        Ok((SESSION.set(&self.caller, &token), ended))
    }

    /// Ends the other sessions that a passkey has opened. Which one it was is
    /// written down nowhere.
    pub fn end_by_passkey(&self, app: &App, db: &Connection) -> Result {
        let sql = "DELETE FROM session WHERE person_id = ? AND via = 'passkey' AND token_hash <> ?";
        db.execute(sql, params![self.who.person, self.session.token_hash])?;
        app.sessions_ended();
        Ok(())
    }
}

pub async fn logout(State(app): State<App>, caller: Caller) -> Answer {
    if app.db().execute("DELETE FROM session WHERE token_hash = ?", [caller.session()])? > 0 {
        app.sessions_ended();
    }
    Ok(Reply { body: json!({}), cookies: vec![SESSION.clear(&caller)] })
}

pub async fn list(State(app): State<App>, member: Member) -> Answer {
    let db = app.db();
    let mut read =
        db.prepare(&format!("SELECT token_hash, via, created, seen, address, agent FROM session WHERE person_id = ? AND {LIVE} ORDER BY seen DESC"))?;
    let session = |r: &rusqlite::Row| {
        let id: Vec<u8> = r.get(0)?;
        let mut session = json!({
            "id": hex::encode(&id), "via": r.get::<_, String>(1)?, "created": r.get::<_, String>(2)?, "seen": r.get::<_, String>(3)?,
            "agent": r.get::<_, String>(5)?, "current": id == member.session.token_hash,
        });
        if let Some(from) = r.get::<_, Option<String>>(4)? {
            session["from"] = json!(from);
        }
        Ok(session)
    };
    let sessions = read.query_map([member.who.person], session)?.collect::<rusqlite::Result<Vec<Value>>>()?;
    Ok(json!({ "sessions": sessions }).into())
}

pub async fn end(State(app): State<App>, member: Member, Path(id): Path<String>) -> Answer {
    let id = hex::decode(id).unwrap_or_default();
    if app.db().execute("DELETE FROM session WHERE token_hash = ? AND person_id = ?", params![id, member.who.person])? == 0 {
        return refuse(StatusCode::NOT_FOUND, "notFound");
    }
    app.sessions_ended();
    let cookies = if id == member.session.token_hash { vec![SESSION.clear(&member.caller)] } else { vec![] };
    Ok(Reply { body: json!({}), cookies })
}

pub async fn end_others(State(app): State<App>, member: Member) -> Answer {
    let mut db = app.db();
    let tx = db.transaction()?;
    let (cookie, ended) = member.end_others(&app, &tx)?;
    tx.commit()?;
    Ok(Reply { body: json!({ "ended": ended }), cookies: vec![cookie] })
}

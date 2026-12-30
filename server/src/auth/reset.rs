//! The way back in for an owner who forgot the password: a recovery code, or one
//! that only whoever runs the server can read, on its console.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use aws_lc_rs::constant_time::verify_slices_are_equal;
use axum::extract::State;
use axum::http::StatusCode;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;

use super::caller::Caller;
use super::limits::Key;
use super::login::{must_be_locked, welcome};
use super::password::{check, hint, store, taken};
use super::refusal::{Answer, Body, Refusal, refuse};
use super::turn::{Place, in_turn};
use super::{OWNER, code, crockford, forget_factors, typed};
use crate::app::App;
use crate::error::Result;
use crate::keybox;
use crate::log::CONSOLE_ONLY;

const VALID: Duration = Duration::from_secs(10 * 60);
/// Asking again within this time prints nothing new.
const QUIET: Duration = Duration::from_secs(60);

/// The codes on the console and when they were printed. A new one leaves the
/// ones before it alone, so nobody can ask a code away from its reader.
#[derive(Default)]
pub struct Codes(Mutex<Vec<(String, Instant)>>);

impl Codes {
    fn printed(&self) -> std::sync::MutexGuard<'_, Vec<(String, Instant)>> {
        let mut codes = self.0.lock().unwrap_or_else(|e| e.into_inner());
        codes.retain(|(_, at)| at.elapsed() < VALID);
        codes
    }

    fn has(&self, code: &str) -> bool {
        self.printed().iter().any(|(known, _)| verify_slices_are_equal(known.as_bytes(), code.as_bytes()).is_ok())
    }
}

pub async fn print(State(app): State<App>) -> Answer {
    must_be_locked(&app.db())?;
    let mut codes = app.door.resets.printed();
    if codes.last().is_none_or(|(_, at)| at.elapsed() >= QUIET) {
        let code = crockford::<12>()?;
        tracing::warn!(target: CONSOLE_ONLY, "somebody wants to reset the password, the code {}-{}-{} is valid for 10 minutes", &code[..4], &code[4..8], &code[8..]);
        codes.push((code, Instant::now()));
    }
    Ok(json!({}).into())
}

#[derive(Deserialize)]
pub struct Reset {
    #[serde(default)]
    code: String,
    #[serde(default)]
    password: String,
}

/// Gives the owner a new password. Whoever knew the old one may have left a
/// way in, so every session ends, and the passkeys, the second factor and open
/// invitations go.
pub async fn reset(State(app): State<App>, caller: Caller, Body(given): Body<Reset>) -> Answer {
    must_be_locked(&app.db())?;
    check(&given.password)?;
    let recovery = keybox::like_a_code(&given.code);
    if !recovery {
        must_have(&app, &caller, &given.code)?;
    }
    in_turn(&app, Place::find(&app, &caller)?, move |app| {
        // Another request may have used it up in the meantime.
        if recovery {
            must_have_recovery(app, &caller, &given.code)?
        } else {
            must_have(app, &caller, &given.code)?
        }
        if taken(app, OWNER, &given.password, Key::ChoosingByCode(OWNER))? {
            return refuse(StatusCode::CONFLICT, "passwordTaken");
        }
        if recovery {
            if !app.keybox.use_code(&given.code)? && !code::spend(app, &app.db(), OWNER, &given.code)? {
                return refuse(StatusCode::UNAUTHORIZED, "resetRefused");
            }
        } else {
            // Whoever knew the old password may have made the ones there are.
            app.keybox.drop_codes()?;
        }
        let reply = store(app, OWNER, &given.password, |tx| {
            let removed = json!({ "tokens": 0, "passkeys": passkeys(tx)?, "twoFactor": code::is_on(tx, OWNER)?, "services": 0 });
            forget_factors(tx, OWNER)?;
            tx.execute_batch("DELETE FROM session; DELETE FROM push WHERE session IS NULL; DELETE FROM invitation")?;
            let mut reply = welcome(app, tx, OWNER, "password", &caller)?;
            reply.body["removed"] = removed;
            reply.body = hint(&given.password, reply.body);
            Ok(reply)
        })?;
        app.door.resets.printed().clear();
        Ok(reply)
    })
    .await
}

/// Wrong codes wait, and the right one does not. It is too long to guess, and
/// strangers must not keep the owner from using it.
fn must_have(app: &App, caller: &Caller, code: &str) -> Result<(), Refusal> {
    if app.door.resets.has(&typed(code)) {
        return Ok(());
    }
    let tries = [Key::reset(caller.origin)];
    app.door.limits.check(&tries)?;
    app.door.limits.count(&tries);
    refuse(StatusCode::UNAUTHORIZED, "resetRefused")
}

/// The right one waits as well here, since each try costs the server a moment.
fn must_have_recovery(app: &App, caller: &Caller, code: &str) -> Result<(), Refusal> {
    let tries = [Key::reset(caller.origin)];
    app.door.limits.check(&tries)?;
    if app.keybox.has_code(code) || code::has(app, &app.db(), OWNER, code)? {
        return Ok(());
    }
    app.door.limits.count(&tries);
    refuse(StatusCode::UNAUTHORIZED, "resetRefused")
}

fn passkeys(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT count(*) FROM passkey WHERE person_id = ?", [OWNER], |r| r.get(0))?)
}

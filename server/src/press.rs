use std::convert::Infallible;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::app::App;
use crate::auth::Who;
use crate::error::Result;

/// The id a client gives to one press of a button, the same for every try.
pub struct Press(Option<String>);

impl<S: Sync> FromRequestParts<S> for Press {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Press, Infallible> {
        Ok(Press(parts.headers.get("idempotency-key").and_then(|id| id.to_str().ok()).map(str::to_owned)))
    }
}

impl Press {
    /// Runs a change like `App::write`. Where an earlier try went through and
    /// only its answer was lost, it says again what came of that.
    pub fn count<T: Serialize + DeserializeOwned>(&self, app: &App, who: &Who, change: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        app.write(who, |db| {
            let Some(id) = &self.0 else { return change(db) };
            let known: Option<Vec<u8>> =
                db.query_row("SELECT outcome FROM press WHERE person_id = ? AND id = ?", params![who.person, id], |r| r.get(0)).optional()?;
            if let Some(outcome) = known {
                return Ok(app.vault.unseal(&outcome)?);
            }
            let outcome = change(db)?;
            db.execute("DELETE FROM press WHERE at < unixepoch('now', '-1 day')", [])?;
            db.execute("INSERT INTO press (person_id, id, outcome) VALUES (?, ?, ?)", params![who.person, id, app.vault.seal(&outcome)?])?;
            Ok(outcome)
        })
    }
}

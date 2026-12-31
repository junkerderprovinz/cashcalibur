//! The optional assistant. It only suggests, and what it answers counts only
//! where it fits what is known here.

mod choices;
mod day;
mod entry;
mod facts;
mod fitting;
pub mod look;
mod money;
mod plain;
pub mod receipt;
mod services;
mod talk;

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{DefaultBodyLimit, Extension, State};
use axum::routing::post;
use axum::{Json, Router, middleware};
use rusqlite::Connection;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::app::App;
use crate::auth::Who;
use crate::error::{Error, Result};
use crate::language::Language;
use crate::people::KI_KEY;
use crate::{patience, settings};
use services::{Line, Listed};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/models", post(models))
        .route("/check", post(check))
        .route("/ask", post(talk::answer))
        .route("/review", post(talk::review))
        .route("/fitting", post(fitting::fitting))
        .route("/receipt", post(receipt::read).layer(DefaultBodyLimit::max(receipt::LARGEST)))
        .layer(middleware::from_fn(patience::keep))
}

/// How often somebody who was invited can have the model of the owner answer
/// within an hour, since the owner pays for it.
const MOST: usize = 120;
const HOUR: Duration = Duration::from_secs(60 * 60);

/// When the hour of a person began and how often they have asked since.
#[derive(Default)]
pub struct Asked(Mutex<HashMap<i64, (Instant, usize)>>);

impl Asked {
    fn count(&self, who: &Who) -> Result {
        if who.owner {
            return Ok(());
        }
        let now = Instant::now();
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, count) = all.entry(who.person).or_insert((now, 0));
        if now.duration_since(*since) >= HOUR {
            (*since, *count) = (now, 0);
        }
        *count += 1;
        if *count <= MOST { Ok(()) } else { Err(Error::Upstream("service_busy")) }
    }
}

/// How the user has set the assistant up, with a switch for each of its tasks.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Setup {
    on: bool,
    service: Option<String>,
    address: Option<String>,
    model: Option<String>,
    ask: bool,
    review: bool,
    sort: bool,
    notes: bool,
    receipts: bool,
    entry: bool,
}

impl Setup {
    fn read(db: &Connection) -> Result<Setup> {
        Ok(settings::read(db, "ki")?.unwrap_or_default())
    }

    /// The set-up, if the assistant is there for this task.
    fn with(db: &Connection, task: impl Fn(&Setup) -> bool) -> Result<Setup> {
        let setup = Setup::read(db)?;
        if setup.on && task(&setup) { Ok(setup) } else { Err(Error::Invalid("ki_off")) }
    }
}

/// The code of the language to write in, that of the page unless another one is
/// asked for.
fn tongue(wanted: Option<String>, page: Language) -> String {
    let fits = |l: &String| (2..=5).contains(&l.len()) && l.chars().all(|c| c.is_ascii_alphabetic() || c == '-');
    wanted.filter(fits).unwrap_or_else(|| page.code().into())
}

/// What somebody sees and the assistant may know. Whoever has not switched it on
/// for themselves cannot use it, and it hears nothing of the accounts they hold.
fn confided<'a>(app: &'a App, who: &Who) -> Result<MutexGuard<'a, Connection>> {
    let db = app.read(who)?;
    if !db.query_row("SELECT assisted FROM person WHERE id = ?", [who.person], |r| r.get::<_, bool>(0))? {
        return Err(Error::Invalid("ki_off"));
    }
    db.execute("INSERT INTO temp.withheld SELECT a.id FROM account a JOIN person p ON p.id = a.holder WHERE NOT p.assisted", [])?;
    db.execute("DELETE FROM temp.visible WHERE account_id IN (SELECT account_id FROM temp.withheld)", [])?;
    Ok(db)
}

/// Whom to ask. What a client leaves out is as it was set up, so a service can
/// be tried before it is kept.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Wanted {
    service: Option<String>,
    address: Option<String>,
    key: Option<String>,
    model: Option<String>,
}

impl Wanted {
    fn line(&self, app: &App, db: &Connection) -> Result<Line> {
        let kept = Setup::read(db)?;
        let same = self.service.is_none() || self.service == kept.service && self.address == kept.address;
        let (service, address) = if same { (&kept.service, &kept.address) } else { (&self.service, &self.address) };
        let key = match &self.key {
            Some(key) if !key.is_empty() => Some(key.clone()),
            // The kept key belongs to the kept service and goes nowhere else.
            _ if same => app.vault.read(db, KI_KEY)?,
            _ => None,
        };
        Line::to(service.as_deref().ok_or(Error::Invalid("ki_service_missing"))?, address.as_deref(), key)
    }

    fn model(&self, app: &App, db: &Connection) -> Result<Model> {
        let line = self.line(app, db)?;
        let kept = Setup::read(db)?.model.filter(|_| self.service.is_none());
        let name = self.model.clone().or(kept).filter(|m| !m.is_empty()).or(line.usual_model().map(str::to_owned));
        Ok(Model { line, name: name.ok_or(Error::Invalid("ki_model_missing"))? })
    }
}

struct Model {
    line: Line,
    name: String,
}

impl Model {
    fn kept(app: &App, db: &Connection) -> Result<Model> {
        Wanted::default().model(app, db)
    }
}

struct Question {
    /// What the model is there for and what it has to keep to.
    task: String,
    /// The matter at hand, as JSON where it holds words of strangers.
    text: String,
    picture: Option<Picture>,
    /// A JSON schema. Services keep it for a while, so nothing personal may
    /// stand in it.
    shape: Value,
}

struct Picture {
    kind: &'static str,
    bytes: Vec<u8>,
}

/// Asks the model because a person wants to know something.
async fn ask_for<T: DeserializeOwned>(app: &App, who: &Who, model: &Model, question: Question, fits: impl Fn(&T) -> bool) -> Result<T> {
    app.asked.count(who)?;
    ask(app, model, question, fits).await
}

/// Asks the model and reads its answer. One that does not have the shape, or
/// that `fits` turns down, gets one more try.
async fn ask<T: DeserializeOwned>(app: &App, model: &Model, mut question: Question, fits: impl Fn(&T) -> bool) -> Result<T> {
    for _ in 0..2 {
        match model.line.say(&app.outside, &model.name, &question).await {
            Ok(text) => match inside(&text).filter(&fits) {
                Some(answer) => return Ok(answer),
                None => tracing::warn!("{} answered something else than it was asked for", model.name),
            },
            Err(Error::Upstream("ki_unclear")) => {}
            Err(e) => return Err(e),
        }
        // The very same question would get the very same answer.
        question.task += "\nYour last answer was turned down. Keep to the shape and to every rule above.";
    }
    Err(Error::Upstream("ki_unclear"))
}

/// Some models think aloud first or put their JSON into a code block.
fn inside<T: DeserializeOwned>(text: &str) -> Option<T> {
    let text = text.rsplit("</think>").next()?;
    serde_json::from_str(text.get(text.find('{')?..=text.rfind('}')?)?).ok()
}

/// An object whose fields are all there and no others, which every service
/// that knows schemas demands. A model fills them in this order, so what it
/// judges by has to stand before the verdict.
fn object(fields: Value) -> Value {
    let names: Vec<&String> = fields.as_object().into_iter().flat_map(|f| f.keys()).collect();
    json!({ "type": "object", "properties": fields, "required": names, "additionalProperties": false })
}

async fn models(State(app): State<App>, Extension(who): Extension<Who>, Json(wanted): Json<Wanted>) -> Result<Json<Vec<Listed>>> {
    who.must_own()?;
    let line = wanted.line(&app, &*app.read(&who)?)?;
    Ok(Json(line.models(&app.outside).await?))
}

#[derive(Deserialize)]
struct Ready {
    ready: bool,
}

async fn check(State(app): State<App>, Extension(who): Extension<Who>, Json(wanted): Json<Wanted>) -> Result<Json<Value>> {
    who.must_own()?;
    let model = wanted.model(&app, &*app.read(&who)?)?;
    let question = Question {
        task: "This is a test of the connection.".into(),
        text: "Set ready to true.".into(),
        picture: None,
        shape: object(json!({ "ready": { "type": "boolean" } })),
    };
    ask(&app, &model, question, |r: &Ready| r.ready).await?;
    Ok(Json(json!({ "model": model.name })))
}

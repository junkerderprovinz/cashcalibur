//! Signing in takes several steps, since the bank asks back. What it asks is
//! shown to the user, and the work goes on with their answer.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use fints_client::SessionState;
use fints_client::jobs::{self, TanChallenge, TanKind};
use fints_client::types::{Blz, TanMedia, TanMediumName, TanMethod, UserId};
use jiff::Timestamp;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{OwnedMutexGuard, mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::banks::{Banks, Found};
use super::{Access, Line, PRODUCT, media, needs_user, read, refused, registration};
use crate::app::App;
use crate::auth::Who;
use crate::commands::Answer;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::ways::{Delivery, Fields, Held, Reach, arrive, keep, typed};
use crate::{outside, secrets, settings};

/// How long signing in may take, from the first question to the last booking.
pub const LIFE: Duration = Duration::from_secs(10 * 60);
/// How long a client waits for the next step before it asks again.
const HOLD: Duration = Duration::from_secs(20);
/// The least time between two looks for a confirmation.
const PAUSE: Duration = Duration::from_secs(2);
/// How long to wait for a fetch that is under way.
const TURN: Duration = Duration::from_secs(60);
/// What fits into the field for the registration number.
const LONGEST_PRODUCT: usize = 25;

#[derive(Default)]
pub struct Desk {
    /// Everybody has at most one.
    sessions: Mutex<HashMap<i64, Session>>,
    /// Whoever sends the PIN of a person holds theirs, so a wrong one is not
    /// tried twice.
    turns: Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>,
}

impl Desk {
    /// For a fetch, which does not queue up behind someone signing in.
    pub fn turn(&self, person: i64) -> Result<OwnedMutexGuard<()>> {
        self.turns(person).try_lock_owned().map_err(|_| Error::Upstream("service_busy"))
    }

    fn turns(&self, person: i64) -> Arc<tokio::sync::Mutex<()>> {
        self.turns.lock().unwrap_or_else(|e| e.into_inner()).entry(person).or_default().clone()
    }

    fn sessions(&self) -> MutexGuard<'_, HashMap<i64, Session>> {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Goes on by itself, so a phone may switch to the app of the bank meanwhile.
struct Session {
    id: String,
    shown: watch::Receiver<Shown>,
    said: mpsc::Sender<(u32, String)>,
    work: JoinHandle<()>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.work.abort();
    }
}

#[derive(Clone, Serialize)]
struct Shown {
    /// Counts the steps, so an answer reaches only the question it was meant
    /// for.
    nr: u32,
    #[serde(flatten)]
    step: Step,
}

#[derive(Clone, Serialize)]
#[serde(tag = "step", rename_all = "lowercase")]
enum Step {
    Working,
    Method {
        methods: Vec<Method>,
    },
    /// Without devices the user types the name of theirs.
    Device {
        devices: Vec<String>,
    },
    /// To be allowed in the app of the bank.
    Confirm {
        text: String,
        /// Whether the bank wants to hear from the user when that is done.
        button: bool,
    },
    Tan {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        picture: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        flicker: Option<String>,
        /// Whether the last TAN was wrong.
        wrong: bool,
    },
    Done {
        name: String,
    },
    #[serde(skip)]
    Failed(&'static str),
}

#[derive(Clone, Serialize)]
struct Method {
    id: String,
    name: String,
}

/// The person in front of the client, as the work sees them.
pub struct User {
    shown: watch::Sender<Shown>,
    said: mpsc::Receiver<(u32, String)>,
}

impl User {
    fn show(&self, step: Step) {
        self.shown.send_modify(|s| *s = Shown { nr: s.nr + 1, step });
    }

    /// Nothing to ask for the moment.
    pub fn busy(&self) {
        if !matches!(self.shown.borrow().step, Step::Working) {
            self.show(Step::Working);
        }
    }

    async fn ask(&mut self, step: Step) -> Result<String> {
        self.show(step);
        let nr = self.shown.borrow().nr;
        while let Some((to, text)) = self.said.recv().await {
            if to == nr {
                self.busy();
                return Ok(text.trim().to_owned());
            }
        }
        Err(Error::Upstream("confirm_missed"))
    }

    /// Asks until the answer is one that can be meant.
    async fn pick(&mut self, step: Step, good: impl Fn(&str) -> bool) -> Result<String> {
        loop {
            let said = self.ask(step.clone()).await?;
            if good(&said) {
                return Ok(said);
            }
        }
    }

    /// Returns the TAN, or nothing when it is time to look whether the user has
    /// confirmed elsewhere.
    pub async fn confirm(&mut self, challenge: &TanChallenge) -> Result<Option<String>> {
        let text = if challenge.challenge_markup { plain(challenge.challenge.as_str()) } else { challenge.challenge.as_str().trim().to_owned() };
        match &challenge.kind {
            TanKind::Typed { media } => {
                let (mut picture, mut flicker) = (None, None);
                match media {
                    Some(TanMedia::Image { mime_type, data }) if mime_type.starts_with("image/") => {
                        picture = Some(format!("data:{mime_type};base64,{}", BASE64.encode(data)));
                    }
                    Some(TanMedia::Flicker(code)) => flicker = Some(code.clone()),
                    _ => {}
                }
                let step = Step::Tan { text, picture, flicker, wrong: challenge.rejected.is_some() };
                self.pick(step, |tan| !tan.is_empty()).await.map(Some)
            }
            TanKind::Decoupled { auto_polling_allowed: Some(false), .. } => {
                self.ask(Step::Confirm { text, button: true }).await?;
                Ok(None)
            }
            TanKind::Decoupled { polls_done, .. } => {
                if *polls_done == 0 {
                    self.show(Step::Confirm { text, button: false });
                }
                let wait = challenge.not_before.map(|at| at.duration_since(Timestamp::now()).unsigned_abs());
                tokio::time::sleep(wait.unwrap_or_default().max(PAUSE)).await;
                Ok(None)
            }
        }
    }
}

/// Takes the markup out of a text of the bank, which may hold line breaks,
/// lists and bold words.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, tag)) = rest.split_once('<') {
        out.push_str(before);
        let (tag, after) = tag.split_once('>').unwrap_or((tag, ""));
        if ["br", "p", "li", "/ul", "/ol"].iter().any(|t| tag.to_lowercase().trim_end_matches([' ', '/']) == *t) {
            out.push('\n');
        }
        rest = after;
    }
    out.push_str(rest);
    let out = out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&nbsp;", " ").replace("&amp;", "&");
    let lines: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.join("\n")
}

#[derive(Deserialize)]
pub struct Find {
    #[serde(default)]
    find: String,
}

#[derive(Serialize)]
pub struct About {
    /// Whether there is a registration number.
    product: bool,
    banks: Vec<Found>,
}

pub async fn about(State(app): State<App>, Query(q): Query<Find>) -> Result<Json<About>> {
    let product = registration(&app.db())?.is_some();
    let banks = Banks::read(app.dir.as_deref())?;
    let banks = banks.find(&q.find).into_iter().take(20).map(Found::from).collect();
    Ok(Json(About { product, banks }))
}

#[derive(Deserialize)]
pub struct Product {
    #[serde(default)]
    since: i64,
    product: String,
}

pub async fn product(State(app): State<App>, Extension(who): Extension<Who>, Json(new): Json<Product>) -> Result<Json<Answer>> {
    who.must_own()?;
    let product = new.product.trim();
    if product.chars().count() > LONGEST_PRODUCT {
        return Err(Error::Invalid("product_wrong"));
    }
    app.write(&who, |db| {
        settings::write(db, PRODUCT, &product)?;
        db.execute("UPDATE bank SET trouble = NULL WHERE way = 'fints' AND trouble IN ('product_missing', 'product_refused')", [])?;
        Ok(())
    })?;
    Answer::new(&app, &who, new.since, Value::Null)
}

#[derive(Deserialize)]
pub struct Start {
    #[serde(default)]
    since: i64,
    /// What the bank is called here. Its own name if left out.
    name: Option<String>,
    /// The name of a connected bank that wants a confirmation or a new PIN.
    again: Option<String>,
    /// Asks for method and device even if they are known from the last time.
    #[serde(default)]
    choose: bool,
    #[serde(default)]
    fields: Fields,
}

struct Plan {
    access: Access,
    name: String,
    /// The bank to renew.
    held: Option<Held>,
    reach: Reach,
    /// The state from the last time, for the method and the device.
    last: Option<SessionState>,
}

impl Plan {
    fn new(app: &App, who: &Who, start: Start) -> Result<Plan> {
        let fields = &start.fields;
        if let Some(name) = start.again {
            let sql = "SELECT id, access, trouble FROM bank WHERE name = ? AND holder = ? AND way = 'fints'";
            let db = app.db();
            let (bank, sealed, trouble): (Id, Option<Vec<u8>>, Option<String>) =
                db.query_row(sql, params![name, who.person], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            let held = Held::read(&db, bank)?;
            let reach = Reach::new(app, &db, Some(bank))?;
            drop(db);
            let mut access: Access = app.vault.unseal(&sealed.ok_or(Error::Upstream("access_missing"))?)?;
            match (typed(fields, "pin"), trouble.as_deref()) {
                (Ok(pin), _) => access.pin = pin.to_owned(),
                (Err(_), Some("pin_wrong")) => return Err(Error::Upstream("pin_wrong")),
                (Err(_), Some("access_locked")) => return Err(Error::Upstream("access_locked")),
                _ => {}
            }
            if let Ok(address) = typed(fields, "address") {
                let address = outside::public(address)?.to_string();
                // The stored PIN only goes to the address it was typed in for.
                if address != access.address {
                    typed(fields, "pin")?;
                    access.address = address;
                }
            }
            let last = access.state.take().filter(|_| !start.choose).and_then(|s| SessionState::from_json(&s).ok());
            return Ok(Plan { access, name, held: Some(held), reach, last });
        }
        let reach = Reach::new(app, &app.db(), None)?;
        let bank = Banks::read(app.dir.as_deref())?.pick(typed(fields, "bank")?).ok_or(Error::Invalid("bank_unknown"))?;
        let (login, pin) = (typed(fields, "login")?.to_owned(), typed(fields, "pin")?.to_owned());
        let address = typed(fields, "address").unwrap_or(&bank.address);
        if address.is_empty() {
            return Err(Error::Invalid("address_missing"));
        }
        let address = outside::public(address)?.into();
        let name = start.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| bank.name.clone());
        let access = Access { code: bank.code, name: bank.name, bic: bank.bic, address, login, pin, state: None };
        Ok(Plan { access, name, held: None, reach, last: None })
    }

    async fn run(self, app: &App, who: &Who, user: &mut User) -> Result<String> {
        let Some(held) = self.held else {
            let mut delivery = sign_in(app, self.access, None, &self.reach, user).await?;
            let access = delivery.access.take().unwrap_or_default();
            return keep(&self.reach, who, "fints", &self.name, false, access, delivery).await;
        };
        let done = async { arrive(&self.reach, &held, sign_in(app, self.access, self.last, &self.reach, user).await?).await };
        if let Err(e) = done.await {
            // Anything else leaves the stored PIN as good or bad as it was.
            if needs_user(e.code()).is_some() {
                held.write(app, |db| Ok(db.execute("UPDATE bank SET trouble = ? WHERE id = ?", params![e.code(), held.id])?))?;
            }
            return Err(e);
        }
        Ok(self.name)
    }
}

async fn sign_in(app: &App, mut access: Access, last: Option<SessionState>, reach: &Reach, user: &mut User) -> Result<Delivery> {
    let client = access.client(app)?;
    let fresh = SessionState::new(&Blz::new(&access.code), &UserId::new(&access.login));
    let mut state = jobs::synchronise(&client, &access.credentials(), &fresh).await.map_err(refused)?.value;
    access.login = state.user_id.to_string();
    let last_method = last.as_ref().and_then(|s| s.tan_method.as_ref());
    if let Some(method) = method(usable(&state), last_method.map(|m| m.as_str()), user).await? {
        state = state.with_tan_method(&method.security_function);
        if method.needs_tan_medium {
            let last = last.and_then(|s| s.tan_medium).map(|d| d.to_string());
            let device = device(app, &access, &state, last, user).await?;
            state = state.with_tan_medium(&TanMediumName::new(device));
        }
    }
    read(app, access, &state, reach, Some(user)).await
}

/// The methods the user has. A bank that knows several versions of the protocol
/// names each of them once per version, the newest last.
fn usable(state: &SessionState) -> Vec<TanMethod> {
    let mut usable: Vec<TanMethod> = vec![];
    for method in state.tan_methods() {
        if state.allowed_security_functions.contains(&method.security_function) {
            usable.retain(|m| m.security_function != method.security_function);
            usable.push(method);
        }
    }
    usable
}

/// None at a bank that leaves no choice.
async fn method(mut usable: Vec<TanMethod>, last: Option<&str>, user: &mut User) -> Result<Option<TanMethod>> {
    let mut place = usable.iter().position(|m| Some(m.security_function.as_str()) == last);
    if place.is_none() && usable.len() > 1 {
        let methods = usable.iter().map(|m| Method { id: m.security_function.to_string(), name: m.name.clone() }).collect();
        let find = |id: &str| usable.iter().position(|m| m.security_function.as_str() == id);
        place = find(&user.pick(Step::Method { methods }, |id| find(id).is_some()).await?);
    }
    Ok(if usable.is_empty() { None } else { Some(usable.swap_remove(place.unwrap_or_default())) })
}

async fn device(app: &App, access: &Access, state: &SessionState, last: Option<String>, user: &mut User) -> Result<String> {
    let product = registration(&app.db())?.unwrap_or_default();
    let mut devices = match media::devices(&Line::new(app), access, &product, state).await {
        Err(Error::Upstream("bank_refused")) => vec![],
        devices => devices?,
    };
    match last {
        Some(last) if devices.is_empty() || devices.contains(&last) => Ok(last),
        _ if devices.len() == 1 => Ok(devices.remove(0)),
        _ => {
            let step = Step::Device { devices: devices.clone() };
            user.pick(step, |name| if devices.is_empty() { !name.is_empty() } else { devices.iter().any(|d| d == name) }).await
        }
    }
}

pub async fn start(State(app): State<App>, Extension(who): Extension<Who>, Json(start): Json<Start>) -> Result<Json<Answer>> {
    if registration(&*app.read(&who)?)?.is_none() {
        return Err(Error::Invalid("product_missing"));
    }
    // Whoever starts anew has given up on what was open.
    app.fints.sessions().remove(&who.person);
    let turn = timeout(TURN, app.fints.turns(who.person).lock_owned()).await.map_err(|_| Error::Upstream("service_busy"))?;
    let since = start.since;
    let plan = Plan::new(&app, &who, start)?;

    let id = hex::encode(secrets::random::<16>()?);
    let (show, shown) = watch::channel(Shown { nr: 0, step: Step::Working });
    let (tell, said) = mpsc::channel(4);
    let work = tokio::spawn({
        // Goes on when the session gets a new cookie, as after a password.
        let (app, who, mut closing) = (app.clone(), Who::of(&app.db(), who.person)?, app.closing());
        async move {
            let mut user = User { shown: show, said };
            let done = tokio::select! {
                done = timeout(LIFE, plan.run(&app, &who, &mut user)) => done.unwrap_or(Err(Error::Upstream("confirm_missed"))),
                _ = closing.begun() => Err(Error::Upstream("service_busy")),
            };
            drop(turn);
            user.show(match done {
                Ok(name) => Step::Done { name },
                Err(e) => {
                    if let Error::Internal(e) = &e {
                        tracing::error!("{e:#}");
                    }
                    Step::Failed(e.code())
                }
            });
        }
    });
    let first = step(&id, &shown.borrow())?;
    app.fints.sessions().insert(who.person, Session { id, shown, said: tell, work });
    Answer::new(&app, &who, since, first)
}

fn step(id: &str, shown: &Shown) -> Result<Value> {
    if let Step::Failed(code) = shown.step {
        return Err(Error::Upstream(code));
    }
    let mut step = json!(shown);
    step["id"] = json!(id);
    Ok(step)
}

#[derive(Deserialize)]
pub struct Said {
    #[serde(default)]
    since: i64,
    /// The step the client shows.
    nr: u32,
    /// A method, a device, a TAN, or anything at all for a button.
    answer: Option<String>,
}

/// Takes an answer and returns the next step as soon as there is one.
pub async fn answer(State(app): State<App>, Extension(who): Extension<Who>, Path(id): Path<String>, Json(said): Json<Said>) -> Result<Json<Answer>> {
    let (mut shown, tell) = {
        let sessions = app.fints.sessions();
        let session = sessions.get(&who.person).filter(|s| s.id == id).ok_or(Error::NotFound)?;
        (session.shown.clone(), session.said.clone())
    };
    if let Some(text) = said.answer {
        drop(app.read(&who)?);
        // A full queue means the same answer came several times.
        let _ = tell.try_send((said.nr, text));
    }
    // Nothing new in time is an answer too.
    let _ = timeout(HOLD, shown.wait_for(|s| s.nr != said.nr)).await;
    let step = step(&id, &shown.borrow())?;
    Answer::new(&app, &who, said.since, step)
}

pub async fn stop(State(app): State<App>, Extension(who): Extension<Who>, Path(id): Path<String>) -> Result<Json<Value>> {
    let (_, mut session) = app.fints.sessions().extract_if(|person, s| *person == who.person && s.id == id).next().ok_or(Error::NotFound)?;
    session.work.abort();
    // The next one can begin once this has really ended.
    let _ = (&mut session.work).await;
    Ok(Json(Value::Null))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_becomes_lines() {
        let text = "Bitte <b>best\u{e4}tigen</b>:<br/>1 &amp; 2<ul><li>Konto</li><li>Betrag</li></ul>";
        assert_eq!(plain(text), "Bitte best\u{e4}tigen:\n1 & 2\nKonto\nBetrag");
    }
}

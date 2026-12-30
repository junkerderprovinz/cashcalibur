//! Who may come in, and how. The routes below `/signin/v1` follow the contract
//! that the page's sign-in speaks.

mod caller;
mod code;
mod invitation;
mod limits;
mod login;
mod me;
mod passkeys;
mod password;
mod refusal;
mod reset;
mod session;
mod turn;

use std::net::IpAddr;

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::uri::Authority;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state, map_response};
use axum::response::Response;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::app::App;
use crate::error::{Error, Result};
use crate::outside::inside;
use crate::secrets::random;
pub use caller::{Caller, Source, proxies};
pub use code::{KEY as RECOVERY_KEY, drop_codes, marker, use_up as use_up_codes};
pub use invitation::{accept, invite, look};
pub use limits::{Key, Limits, block};
pub use me::ASK;
pub use password::must_know;
pub use refusal::Refusal;
use session::find;
pub use session::{enter, is_in, must_be_fresh, sweep};

const NAME: &str = "CashCalibur";
pub const OWNER: i64 = 1;
/// The most a body may have where nobody has signed in yet.
pub const LARGEST: usize = 64 << 10;

/// What only lives in memory: wrong tries, and codes that count once.
#[derive(Default)]
pub struct Door {
    limits: Limits,
    answered: passkeys::Answered,
    resets: reset::Codes,
    waiting: turn::Waiting,
}

/// The person behind a request.
#[derive(Debug, Clone)]
pub struct Who {
    pub person: i64,
    pub name: String,
    pub owner: bool,
    by: By,
}

/// What lets somebody in.
#[derive(Debug, Clone)]
enum By {
    App,
    NoPassword,
    Session(Vec<u8>),
}

impl Who {
    /// Stands for the app itself, as in a scheduled fetch.
    pub fn owner() -> Who {
        Who { person: OWNER, name: String::new(), owner: true, by: By::App }
    }

    pub fn of(db: &Connection, person: i64) -> Result<Who> {
        Ok(db.query_row("SELECT name, owner FROM person WHERE id = ?", [person], |r| Ok(Who { person, name: r.get(0)?, owner: r.get(1)?, by: By::App }))?)
    }

    /// A request may hold its body back until long after it was let in.
    pub fn must_still_be_in(&self, db: &Connection) -> Result {
        let is_in = match &self.by {
            By::App => true,
            By::NoPassword => !password_set(db)?,
            By::Session(token_hash) => session::lives(db, token_hash)?,
        };
        if is_in { Ok(()) } else { Err(Error::SignedOut) }
    }

    pub fn must_own(&self) -> Result {
        if self.owner { Ok(()) } else { Err(Error::OwnerOnly) }
    }

    /// How the contract speaks of somebody who came in by `via`.
    fn visitor(&self, via: &str) -> Value {
        let mut visitor = json!({ "account": self.person.to_string(), "role": if self.owner { "admin" } else { "partner" }, "via": via });
        if !self.name.is_empty() {
            visitor["name"] = json!(self.name);
        }
        visitor
    }
}

pub fn routes(app: &App) -> Router<App> {
    Router::new()
        .route("/options", get(login::options))
        .route("/login", post(login::login))
        .route("/login/totp", post(login::with_code))
        .route("/login/passkey/options", post(passkeys::ask))
        .route("/login/passkey", post(passkeys::login))
        .route("/logout", post(session::logout))
        .route("/reset-code", post(reset::print))
        .route("/reset", post(reset::reset))
        .route("/me", get(me::show))
        .route("/me/password", put(password::put).delete(password::remove))
        .route("/me/confirm", post(password::confirm))
        .route("/me/sessions", get(session::list).delete(session::end_others))
        .route("/me/sessions/{id}", delete(session::end))
        .route("/me/totp", post(code::set_up).delete(code::turn_off))
        .route("/me/totp/confirm", post(code::confirm))
        .route("/me/totp/codes", post(code::renew_codes))
        .route("/me/passkeys", get(passkeys::list).post(passkeys::add))
        .route("/me/passkeys/options", post(passkeys::offer))
        .route("/me/passkeys/{id}", patch(passkeys::rename).delete(passkeys::remove))
        .route("/settings", get(me::settings).patch(me::set))
        // The page asks for these, whether they are offered or not.
        .route("/me/tokens", get(|| async { Json(json!({ "tokens": [] })) }))
        .route("/methods/oidc", get(|| async { Json(json!({ "services": [] })) }))
        .fallback(|| async { Refusal::Code(StatusCode::NOT_FOUND, "notFound") })
        .layer(DefaultBodyLimit::max(LARGEST))
        .layer(from_fn_with_state(app.clone(), under_a_known_name))
        .layer(map_response(|mut answer: Response| async {
            answer.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            answer
        }))
}

/// Keeps a stranger's host name from reaching an app without a password.
async fn under_a_known_name(State(app): State<App>, caller: Caller, request: Request, next: Next) -> Result<Response> {
    find(&app, &app.db(), &caller)?;
    Ok(next.run(request).await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Nothing has been set up yet.
    fresh: bool,
    locked: bool,
    signed_in: bool,
}

pub async fn status(State(app): State<App>, caller: Caller) -> Result<Json<Status>> {
    let db = app.db();
    Ok(Json(Status {
        fresh: !db.query_row("SELECT EXISTS (SELECT 1 FROM category)", [], |r| r.get(0))?,
        locked: password_set(&db)?,
        signed_in: find(&app, &db, &caller)?.is_some(),
    }))
}

pub async fn require(State(app): State<App>, caller: Caller, mut request: Request, next: Next) -> Result<Response> {
    // A picture on another website is enough to send one of these, and some of
    // them cost a lot of work.
    if !from_here(request.headers()) {
        return Err(Error::SignedOut);
    }
    let found = find(&app, &app.db(), &caller)?.ok_or(Error::SignedOut)?;
    request.extensions_mut().insert(found.who);
    Ok(next.run(request).await)
}

/// Keeps other websites from sending changes along with the visitor's cookie,
/// or to an app that runs without a password.
pub async fn same_site(request: Request, next: Next) -> Result<Response> {
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    if reads || from_here(request.headers()) { Ok(next.run(request).await) } else { Err(Error::SignedOut) }
}

/// Browsers say where a request comes from in `Sec-Fetch-Site`, except to a
/// server without HTTPS, which only gets the `Origin`. Apps send neither.
fn from_here(headers: &HeaderMap) -> bool {
    let text = |name| headers.get(name)?.to_str().ok();
    match (text("sec-fetch-site"), text("origin")) {
        (Some(site), _) => matches!(site, "same-origin" | "none"),
        (None, Some(origin)) => origin.split_once("://").is_some_and(|(_, at)| Some(at) == text("host")),
        (None, None) => true,
    }
}

/// Any website can point its own name at this server and would then count as
/// the app itself, so an app without a password only answers to names that
/// nobody outside can own.
fn at_home(app: &App, caller: &Caller) -> bool {
    let Some(host) = caller.header("host") else { return true };
    let Ok(host) = host.to_lowercase().parse::<Authority>() else { return false };
    let host = host.host().trim_end_matches('.');
    // Providers hand names below .arpa to their customers, all but this one.
    let given_out = host.ends_with(".arpa") && !host.ends_with(".home.arpa");
    host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok() || inside(host) && !given_out || app.hosts.iter().any(|h| h == host)
}

pub fn password_set(db: &Connection) -> Result<bool> {
    Ok(db.query_row("SELECT password IS NOT NULL FROM person WHERE owner", [], |r| r.get(0))?)
}

/// Takes the second factor and the passkeys of a person away.
fn forget_factors(db: &Connection, person: i64) -> Result {
    code::forget(db, person)?;
    passkeys::forget(db, person)
}

pub fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// A code people can type, in an alphabet without lookalikes.
fn crockford<const N: usize>() -> Result<String> {
    Ok(random::<N>()?.iter().map(|b| char::from(b"0123456789ABCDEFGHJKMNPQRSTVWXYZ"[usize::from(b & 31)])).collect())
}

/// Reads a code the way people type it.
fn typed(code: &str) -> String {
    let same = |c: char| match c.to_ascii_uppercase() {
        'I' | 'L' => '1',
        'O' => '0',
        c => c,
    };
    code.chars().filter(|c| !c.is_whitespace() && *c != '-').map(same).collect()
}

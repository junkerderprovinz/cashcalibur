//! What answers in front of the app. While the key is locked, because the data
//! folder was moved to another machine, that is the page, which asks for the
//! password, and nothing of the app. The same goes while the data gets a new key.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::task::{Context as Task, Poll};
use std::time::Duration;

use anyhow::Context;
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use hyper::body::{Frame, SizeHint};
use ipnet::IpNet;
use serde::Deserialize;
use serde_json::json;
use tokio::time::{sleep, timeout};
use tower::ServiceExt;
use tower_http::compression::CompressionLayer;

use crate::app::{App, Closing};
use crate::auth::{self, Key, Limits, Refusal, Source, block};
use crate::error::Result;
use crate::keybox::Keybox;
use crate::{renewal, web};

/// How many tries wait for the one before them. More would only keep the owner
/// out.
const WAITING: usize = 5;
/// Holds back the answer to a wrong secret and every try behind it.
const PAUSE: Duration = Duration::from_secs(1);
/// How long an answer may still take once the app is to close.
const GRACE: Duration = Duration::from_secs(3);
/// How long work that nobody can break off may take after that.
const LONGEST_END: Duration = Duration::from_secs(180);
/// Between two tries to start the app again.
const AGAIN: Duration = Duration::from_secs(10);

struct Door {
    keybox: Arc<Keybox>,
    proxies: Vec<IpNet>,
    start: Box<dyn Fn() -> anyhow::Result<App> + Send + Sync>,
    stage: Mutex<Stage>,
    turn: tokio::sync::Mutex<()>,
    limits: Limits,
    /// The networks the tries come from that wait or have their turn.
    tries: Mutex<Vec<IpAddr>>,
}

enum Stage {
    /// Nobody has opened the key so far.
    Locked,
    /// The data gets a new key, and then the app comes back by itself.
    Away,
    Open(Router, Closing),
}

/// A place among the tries, free again however the try ends.
struct Place {
    door: Arc<Door>,
    address: IpAddr,
}

/// Hands every request over to the app from the moment the key opens. `start`
/// makes the app and may run again, on a thread that may block.
pub fn router(keybox: Arc<Keybox>, proxies: &str, start: impl Fn() -> anyhow::Result<App> + Send + Sync + 'static) -> anyhow::Result<Router> {
    let locked = keybox.state().locked;
    let door = Arc::new(Door {
        keybox,
        proxies: auth::proxies(proxies).context("read TRUSTED_PROXY")?,
        start: Box::new(start),
        stage: Mutex::new(if locked { Stage::Locked } else { Stage::Away }),
        turn: tokio::sync::Mutex::default(),
        limits: Limits::default(),
        tries: Mutex::default(),
    });
    if !locked && door.keybox.is_changing() {
        tokio::spawn(come_back(door.clone()));
    } else if !locked {
        door.start()?;
    }
    let api = Router::new()
        .route("/session", get(session).fallback(turn_away))
        .route("/start-secret", post(take).fallback(turn_away).layer(DefaultBodyLimit::max(auth::LARGEST)))
        .fallback(turn_away);
    Ok(Router::new()
        .nest("/api", api)
        .route("/health", get(|| async { "ok" }))
        .fallback(web::serve)
        .layer(from_fn(auth::same_site))
        .layer(CompressionLayer::new().no_br())
        .layer(from_fn_with_state(door.clone(), pass_on))
        .with_state(door))
}

async fn session(State(door): State<Arc<Door>>) -> Json<serde_json::Value> {
    let why = if door.is_locked() { "waitsForKey" } else { "renewing" };
    Json(json!({ "fresh": false, "locked": true, "signedIn": false, why: true }))
}

async fn turn_away(State(door): State<Arc<Door>>) -> Response {
    if door.is_locked() { refuse(StatusCode::LOCKED, "start_locked") } else { refuse(StatusCode::SERVICE_UNAVAILABLE, "renewing") }
}

async fn pass_on(State(door): State<Arc<Door>>, request: Request, next: Next) -> Response {
    let open = match &*door.stage() {
        Stage::Open(app, closing) if !closing.has_begun() => Some((app.clone(), closing.clone())),
        _ => None,
    };
    let Some((app, mut closing)) = open else { return next.run(request).await };
    let mut end: End = Box::pin(async move {
        closing.begun().await;
        sleep(GRACE).await;
    });
    tokio::select! {
        Ok(answer) = app.oneshot(request) => answer.map(|answer| Body::new(Cut { answer, end: Some(end) })),
        () = &mut end => refuse(StatusCode::SERVICE_UNAVAILABLE, "renewing"),
    }
}

type End = Pin<Box<dyn Future<Output = ()> + Send>>;

/// An answer that breaks off when the app closes, since it may hold on to it.
struct Cut {
    answer: Body,
    end: Option<End>,
}

impl HttpBody for Cut {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Task<'_>) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        if self.end.as_mut().is_some_and(|end| end.as_mut().poll(cx).is_ready()) {
            (self.answer, self.end) = (Body::empty(), None);
            return Poll::Ready(Some(Err(axum::Error::new("the app is closed"))));
        }
        Pin::new(&mut self.answer).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.answer.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.answer.size_hint()
    }
}

/// Waits until the app is to close and brings it back with a new key.
async fn attend(door: Weak<Door>, dir: Option<PathBuf>, mut closing: Closing) {
    if !closing.begun().await {
        return;
    }
    let Some(door) = door.upgrade() else { return };
    *door.stage() = Stage::Away;
    tracing::info!("The data gets a new key, and the app is closed until then");
    let closed = timeout(GRACE + LONGEST_END, closing.over()).await.is_ok();
    match dir {
        Some(dir) if closed => {
            let keybox = door.keybox.clone();
            let done = tokio::task::spawn_blocking(move || renewal::swap(&dir, &keybox)).await;
            if let Err(e) = done.map_err(Into::into).flatten() {
                tracing::error!("put a new key in place: {e:#}");
            }
        }
        _ => tracing::error!("put a new key in place: something still uses the app"),
    }
    come_back(door).await;
}

/// Starts the app, over and over if it has to be.
async fn come_back(door: Arc<Door>) {
    loop {
        let starting = door.clone();
        match tokio::task::spawn_blocking(move || starting.start()).await.map_err(Into::into).flatten() {
            Ok(()) => return,
            Err(e) => tracing::error!("start again: {e:#}"),
        }
        sleep(AGAIN).await;
    }
}

#[derive(Deserialize)]
struct Try {
    secret: String,
}

async fn take(State(door): State<Arc<Door>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(given): Json<Try>) -> Result<Response> {
    let source = Source::of(&door.proxies, peer, &headers);
    let tries = [Key::start((!source.shared).then_some(source.address))];
    if let Err(Refusal::Throttled(wait)) = door.limits.check(&tries) {
        return Ok(busy(wait));
    }
    // Those who share an address share its places. The last one stays for others.
    let most = if source.shared { WAITING } else { 1 };
    // One more is for the home network, however many strangers there are.
    let all = WAITING + 1 + usize::from(!source.shared && at_home(source.address));
    let Some(place) = Place::find(door, block(source.address), most, all) else { return Ok(busy(PAUSE * WAITING as u32)) };
    // Whoever hangs up early does not cut the pause short.
    tokio::spawn(async move {
        let _turn = place.door.turn.lock().await;
        let opening = place.door.clone();
        if tokio::task::spawn_blocking(move || opening.open(&given.secret)).await?? {
            return Ok(Json(json!({})).into_response());
        }
        place.door.limits.count(&tries);
        tokio::time::sleep(PAUSE).await;
        Ok(refuse(StatusCode::FORBIDDEN, "start_secret"))
    })
    .await?
}

fn at_home(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_loopback() || ip.is_unicast_link_local(),
    }
}

impl Place {
    /// None if `all` places are taken or the address already has `most` of them.
    fn find(door: Arc<Door>, address: IpAddr, most: usize, all: usize) -> Option<Place> {
        let mut tries = door.tries();
        if tries.len() >= all || tries.iter().filter(|a| **a == address).count() >= most {
            return None;
        }
        tries.push(address);
        drop(tries);
        Some(Place { door, address })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut tries = self.door.tries();
        if let Some(at) = tries.iter().position(|a| *a == self.address) {
            tries.swap_remove(at);
        }
    }
}

impl Door {
    fn tries(&self) -> MutexGuard<'_, Vec<IpAddr>> {
        self.tries.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn stage(&self) -> MutexGuard<'_, Stage> {
        self.stage.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_locked(&self) -> bool {
        matches!(*self.stage(), Stage::Locked)
    }

    fn open(self: &Arc<Door>, secret: &str) -> Result<bool> {
        if self.is_locked() {
            if !self.keybox.unlock(secret)? {
                return Ok(false);
            }
            self.start()?;
        }
        Ok(true)
    }

    fn start(self: &Arc<Door>) -> anyhow::Result<()> {
        let app = (self.start)()?;
        tokio::spawn(attend(Arc::downgrade(self), app.dir.clone(), app.closing()));
        let closing = app.closing();
        *self.stage() = Stage::Open(app.router(), closing);
        Ok(())
    }
}

fn busy(wait: Duration) -> Response {
    let seconds = wait.as_secs_f64().ceil().to_string();
    ([(header::RETRY_AFTER, seconds)], refuse(StatusCode::TOO_MANY_REQUESTS, "start_busy")).into_response()
}

fn refuse(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code }))).into_response()
}

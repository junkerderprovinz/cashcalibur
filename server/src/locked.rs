//! What answers while the key is locked, because the data folder was moved to
//! another machine: the page, which asks for the password, and nothing of the
//! app.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use ipnet::IpNet;
use serde::Deserialize;
use serde_json::json;
use tower::ServiceExt;
use tower_http::compression::CompressionLayer;

use crate::auth::{self, Key, Limits, Refusal, Source, block};
use crate::error::Result;
use crate::keybox::Keybox;
use crate::web;

/// How many tries wait for the one before them. More would only keep the owner
/// out.
const WAITING: usize = 5;
/// Holds back the answer to a wrong secret and every try behind it.
const PAUSE: Duration = Duration::from_secs(1);

struct Door {
    keybox: Arc<Keybox>,
    proxies: Vec<IpNet>,
    start: Box<dyn Fn() -> anyhow::Result<Router> + Send + Sync>,
    /// The app, once the key is open.
    app: OnceLock<Router>,
    turn: tokio::sync::Mutex<()>,
    limits: Limits,
    /// The networks the tries come from that wait or have their turn.
    tries: Mutex<Vec<IpAddr>>,
}

/// A place among the tries, free again however the try ends.
struct Place {
    door: Arc<Door>,
    address: IpAddr,
}

/// Hands every request over to the app from the moment the key opens. `start`
/// makes the app and runs on a thread that may block.
pub fn router(keybox: Arc<Keybox>, proxies: &str, start: impl Fn() -> anyhow::Result<Router> + Send + Sync + 'static) -> anyhow::Result<Router> {
    let door = Arc::new(Door {
        keybox,
        proxies: auth::proxies(proxies)?,
        start: Box::new(start),
        app: OnceLock::new(),
        turn: tokio::sync::Mutex::default(),
        limits: Limits::default(),
        tries: Mutex::default(),
    });
    let locked = || async { refuse(StatusCode::LOCKED, "start_locked") };
    let session = || async { Json(json!({ "fresh": false, "locked": true, "signedIn": false, "waitsForKey": true })) };
    let api = Router::new()
        .route("/session", get(session).fallback(locked))
        .route("/start-secret", post(take).fallback(locked).layer(DefaultBodyLimit::max(auth::LARGEST)))
        .fallback(locked);
    Ok(Router::new()
        .nest("/api", api)
        .route("/health", get(|| async { "ok" }))
        .fallback(web::serve)
        .layer(from_fn(auth::same_site))
        .layer(CompressionLayer::new().no_br())
        .layer(from_fn_with_state(door.clone(), pass_on))
        .with_state(door))
}

async fn pass_on(State(door): State<Arc<Door>>, request: Request, next: Next) -> Response {
    match door.app.get() {
        Some(app) => app.clone().oneshot(request).await.into_response(),
        None => next.run(request).await,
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

    fn open(&self, secret: &str) -> Result<bool> {
        if self.app.get().is_none() {
            if !self.keybox.unlock(secret)? {
                return Ok(false);
            }
            let _ = self.app.set((self.start)()?);
        }
        Ok(true)
    }
}

fn busy(wait: Duration) -> Response {
    let seconds = wait.as_secs_f64().ceil().to_string();
    ([(header::RETRY_AFTER, seconds)], refuse(StatusCode::TOO_MANY_REQUESTS, "start_busy")).into_response()
}

fn refuse(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code }))).into_response()
}

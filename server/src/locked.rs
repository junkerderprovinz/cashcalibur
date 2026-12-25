//! What answers while the key is locked, because the data folder was moved to
//! another machine: the page, which asks for the password, and nothing of the
//! app.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::{Mutex, Semaphore};
use tower::ServiceExt;
use tower_http::compression::CompressionLayer;

use crate::auth;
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
    start: Box<dyn Fn() -> anyhow::Result<Router> + Send + Sync>,
    /// The app, once the key is open.
    app: OnceLock<Router>,
    turn: Mutex<()>,
    room: Semaphore,
}

/// Hands every request over to the app from the moment the key opens. `start`
/// makes the app and runs on a thread that may block.
pub fn router(keybox: Arc<Keybox>, start: impl Fn() -> anyhow::Result<Router> + Send + Sync + 'static) -> Router {
    let door = Arc::new(Door { keybox, start: Box::new(start), app: OnceLock::new(), turn: Mutex::new(()), room: Semaphore::new(WAITING + 1) });
    let locked = || async { refuse(StatusCode::LOCKED, "start_locked") };
    let session = || async { Json(json!({ "fresh": false, "locked": true, "signedIn": false, "waitsForKey": true })) };
    let api = Router::new().route("/session", get(session).fallback(locked)).route("/start-secret", post(take).fallback(locked)).fallback(locked);
    Router::new()
        .nest("/api", api)
        .route("/health", get(|| async { "ok" }))
        .fallback(web::serve)
        .layer(from_fn(auth::same_site))
        .layer(CompressionLayer::new())
        .layer(from_fn_with_state(door.clone(), pass_on))
        .with_state(door)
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

async fn take(State(door): State<Arc<Door>>, Json(given): Json<Try>) -> Result<Response> {
    // Whoever hangs up early does not cut the pause short.
    tokio::spawn(async move {
        let Ok(_room) = door.room.try_acquire() else {
            return Ok(([(header::RETRY_AFTER, WAITING.to_string())], refuse(StatusCode::TOO_MANY_REQUESTS, "start_busy")).into_response());
        };
        let _turn = door.turn.lock().await;
        let opening = door.clone();
        if tokio::task::spawn_blocking(move || opening.open(&given.secret)).await?? {
            return Ok(Json(json!({})).into_response());
        }
        tokio::time::sleep(PAUSE).await;
        Ok(refuse(StatusCode::FORBIDDEN, "start_secret"))
    })
    .await?
}

impl Door {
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

fn refuse(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code }))).into_response()
}

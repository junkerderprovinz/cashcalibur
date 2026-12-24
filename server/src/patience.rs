//! Keeps the line open while an answer takes its time. Proxies give up on a
//! server that says nothing for a minute, and a model at home often needs two.

use std::time::Duration;

use axum::Extension;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::header::CONTENT_TYPE;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use futures_util::{StreamExt, stream};
use tokio::time::timeout;

const SILENCE: Duration = Duration::from_secs(20);

/// Marks an answer that is still being worked on, which a compressor would
/// hold back.
#[derive(Clone)]
pub struct Late;

/// Sends spaces ahead of JSON that takes long, where they mean nothing. The
/// status has gone out by then, so a late refusal only shows in the body.
pub async fn keep(request: Request, next: Next) -> Response {
    let mut work = Box::pin(next.run(request));
    if let Ok(answer) = timeout(SILENCE, &mut work).await {
        return answer;
    }
    let space = || Ok(Bytes::from_static(b" "));
    let rest = stream::unfold(Some(work), move |work| async move {
        let mut work = work?;
        Some(match timeout(SILENCE, &mut work).await {
            Ok(answer) => (to_bytes(answer.into_body(), usize::MAX).await, None),
            Err(_) => (space(), Some(work)),
        })
    });
    let body = Body::from_stream(stream::iter([space()]).chain(rest));
    ([(CONTENT_TYPE.as_str(), "application/json"), ("x-accel-buffering", "no")], Extension(Late), body).into_response()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::body::{Body, to_bytes};
    use axum::http::StatusCode;
    use axum::routing::get;
    use axum::{Json, Router, middleware};
    use serde_json::{Value, json};
    use tokio::time::{Instant, sleep};
    use tower::ServiceExt;

    use super::*;
    use crate::error::Error;

    async fn ask(path: &str) -> (StatusCode, Duration, Value) {
        let router = Router::new()
            .route("/quick", get(|| async { Error::NotFound }))
            .route(
                "/slow",
                get(|| async {
                    sleep(Duration::from_secs(130)).await;
                    Json(json!({ "total": 5 }))
                }),
            )
            .route(
                "/fails",
                get(|| async {
                    sleep(Duration::from_secs(130)).await;
                    Error::Upstream("ki_unclear")
                }),
            )
            .layer(middleware::from_fn(keep));
        let asked = Instant::now();
        let answer = router.oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        let (status, waited) = (answer.status(), asked.elapsed());
        (status, waited, serde_json::from_slice(&to_bytes(answer.into_body(), 1000).await.unwrap()).unwrap())
    }

    #[tokio::test(start_paused = true)]
    async fn a_quick_answer_goes_out_as_it_is() {
        assert_eq!(ask("/quick").await, (StatusCode::NOT_FOUND, Duration::ZERO, json!({ "error": "not_found" })));
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_answer_begins_before_it_is_ready() {
        let (status, waited, answer) = ask("/slow").await;
        assert!(waited < Duration::from_secs(60), "{waited:?}");
        assert_eq!((status, answer), (StatusCode::OK, json!({ "total": 5 })));
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_refusal_still_names_its_reason() {
        assert_eq!(ask("/fails").await.2, json!({ "error": "ki_unclear" }));
    }
}

use std::time::Duration;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use axum::http::{StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Response};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::app::App;
use crate::error::Error;

/// Why the sign-in turns something down, in the words of its contract.
#[derive(Debug)]
pub enum Refusal {
    Code(StatusCode, &'static str),
    Throttled(Duration),
    /// The sign-in was too long ago for this.
    SignInAgain {
        ask_password: bool,
        /// The person has a second factor, whose code goes with the password.
        ask_code: bool,
    },
    Other(Error),
}

impl<E: Into<Error>> From<E> for Refusal {
    fn from(e: E) -> Self {
        Refusal::Other(e.into())
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        match self {
            Refusal::Code(status, code) => (status, Json(json!({ "error": code }))).into_response(),
            Refusal::Throttled(wait) => {
                let seconds = wait.as_secs_f64().ceil().max(1.0) as u64;
                let body = Json(json!({ "error": "throttled", "retryAfter": seconds }));
                (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, seconds.to_string())], body).into_response()
            }
            Refusal::SignInAgain { ask_password, ask_code } => {
                let mut body = json!({ "error": "signInAgain", "askPassword": ask_password });
                if ask_code {
                    body["askCode"] = json!(true);
                }
                (StatusCode::FORBIDDEN, Json(body)).into_response()
            }
            Refusal::Other(e) => e.into_response(),
        }
    }
}

pub fn refuse<T>(status: StatusCode, code: &'static str) -> Result<T, Refusal> {
    Err(Refusal::Code(status, code))
}

/// An answer and the cookies that come with it.
pub struct Reply {
    pub body: Value,
    pub cookies: Vec<String>,
}

pub type Answer = Result<Reply, Refusal>;

impl From<Value> for Reply {
    fn from(body: Value) -> Reply {
        Reply { body, cookies: vec![] }
    }
}

impl IntoResponse for Reply {
    fn into_response(self) -> Response {
        (AppendHeaders(self.cookies.into_iter().map(|c| (header::SET_COOKIE, c))), Json(self.body)).into_response()
    }
}

/// A JSON body, where none at all stands for an empty object.
pub struct Body<T>(pub T);

impl<T: DeserializeOwned> FromRequest<App> for Body<T> {
    type Rejection = Refusal;

    async fn from_request(request: Request, app: &App) -> Result<Body<T>, Refusal> {
        let json = request.headers().get(header::CONTENT_TYPE).is_some_and(|kind| kind.as_bytes().starts_with(b"application/json"));
        let Ok(bytes) = Bytes::from_request(request, app).await else { return refuse(StatusCode::PAYLOAD_TOO_LARGE, "tooLarge") };
        let text = if bytes.is_empty() { b"{}" } else { &bytes[..] };
        if !json && !bytes.is_empty() {
            return refuse(StatusCode::UNSUPPORTED_MEDIA_TYPE, "notJSON");
        }
        serde_json::from_slice(text).map(Body).or_else(|_| refuse(StatusCode::BAD_REQUEST, "badRequest"))
    }
}

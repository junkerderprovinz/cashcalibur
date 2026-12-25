use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

pub type Result<T = (), E = Error> = std::result::Result<T, E>;

/// What a client gets instead of an answer. The code is for the client to
/// translate, so no sentence leaves the server.
#[derive(Debug)]
pub enum Error {
    SignedOut,
    /// Only the owner of the app may do this.
    OwnerOnly,
    /// Only whoever holds the account may do this.
    HolderOnly,
    NotFound,
    Invalid(&'static str),
    /// A bank or another service outside did not do its part.
    Upstream(&'static str),
    Internal(anyhow::Error),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::SignedOut => "signed_out",
            Error::OwnerOnly => "owner_only",
            Error::HolderOnly => "holder_only",
            Error::NotFound => "not_found",
            Error::Invalid(code) | Error::Upstream(code) => code,
            Error::Internal(_) => "internal",
        }
    }
}

impl<E: Into<anyhow::Error>> From<E> for Error {
    fn from(e: E) -> Self {
        let e = e.into();
        match e.downcast_ref::<rusqlite::Error>() {
            Some(rusqlite::Error::QueryReturnedNoRows) => Error::NotFound,
            // The name of a constraint in the schema.
            Some(rusqlite::Error::SqliteFailure(_, Some(what))) if what.ends_with("amount_too_large") => Error::Invalid("amount_too_large"),
            _ => Error::Internal(e),
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = match &self {
            Error::SignedOut => StatusCode::UNAUTHORIZED,
            Error::OwnerOnly | Error::HolderOnly => StatusCode::FORBIDDEN,
            Error::NotFound => StatusCode::NOT_FOUND,
            Error::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Error::Upstream(_) => StatusCode::BAD_GATEWAY,
            Error::Internal(e) => {
                tracing::error!("{e:#}");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        (status, Json(json!({ "error": self.code() }))).into_response()
    }
}

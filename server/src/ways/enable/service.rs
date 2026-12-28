use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::KeyPair;
use aws_lc_rs::signature::RSA_PKCS1_SHA256;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use jiff::Timestamp;
use reqwest::RequestBuilder;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::App;
use crate::error::{Error, Result};
use crate::outside::{self, Outside};

const API: &str = "https://api.enablebanking.com";
/// Where the vault keeps the login.
pub const LOGIN: &str = "enable";
const HOUR: i64 = 60 * 60;

#[derive(Serialize, Deserialize)]
pub struct Login {
    pub app: String,
    /// The private key as it stood in the file.
    pub key: String,
}

#[derive(Deserialize)]
struct Refusal {
    error: Option<String>,
}

pub struct Service<'a> {
    outside: &'a Outside,
    token: String,
}

impl<'a> Service<'a> {
    pub fn of(app: &'a App) -> Result<Service<'a>> {
        let login: Option<Login> = app.vault.read(&app.db(), LOGIN)?;
        Service::with(&app.outside, &login.ok_or(Error::Invalid("enable_missing"))?)
    }

    pub fn with(outside: &'a Outside, login: &Login) -> Result<Service<'a>> {
        Ok(Service { outside, token: token(login)? })
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Result<T> {
        self.ask(self.outside.get(&format!("{API}{path}")).query(query)).await
    }

    pub async fn post<T: DeserializeOwned>(&self, path: &str, body: &Value) -> Result<T> {
        self.ask(self.outside.post(&format!("{API}{path}")).json(body)).await
    }

    async fn ask<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T> {
        let response = outside::reach(request.bearer_auth(&self.token)).await?;
        let status = response.status();
        if status.is_success() {
            return outside::read(response).await;
        }
        let said = outside::read::<Refusal>(response).await.ok().and_then(|r| r.error).unwrap_or_default();
        tracing::warn!("Enable Banking answered {status} {said}");
        Err(match said.as_str() {
            "EXPIRED_SESSION" | "CLOSED_SESSION" | "REVOKED_SESSION" | "SESSION_DOES_NOT_EXIST" => Error::Upstream("access_expired"),
            "EXPIRED_AUTHORIZATION_CODE" | "WRONG_AUTHORIZATION_CODE" | "ALREADY_AUTHORIZED" => Error::Upstream("authorization_failed"),
            "ASPSP_RATE_LIMIT_EXCEEDED" => Error::Upstream("fetches_used"),
            "REDIRECT_URI_NOT_ALLOWED" => Error::Upstream("redirect_not_allowed"),
            "NO_ACCOUNTS_ADDED" => Error::Upstream("no_accounts"),
            _ => outside::refusal(status),
        })
    }
}

/// Signs a token for the next hour.
fn token(login: &Login) -> Result<String> {
    let key = private_key(&login.key).ok_or(Error::Invalid("key_wrong"))?;
    let now = Timestamp::now().as_second();
    let part = |value: Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let head = part(json!({ "typ": "JWT", "alg": "RS256", "kid": login.app }));
    let body = part(json!({ "iss": "enablebanking.com", "aud": "api.enablebanking.com", "iat": now, "exp": now + HOUR }));
    let signed = format!("{head}.{body}");
    let mut signature = vec![0; key.public_modulus_len()];
    key.sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), signed.as_bytes(), &mut signature).map_err(|_| anyhow::anyhow!("sign the token"))?;
    Ok(format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

/// Reads the file Enable Banking hands out, or one made with an older OpenSSL.
fn private_key(pem: &str) -> Option<KeyPair> {
    let (_, rest) = pem.split_once("-----BEGIN ")?;
    let (kind, rest) = rest.split_once("-----")?;
    let (inside, _) = rest.split_once("-----END ")?;
    let der = STANDARD.decode(inside.split_whitespace().collect::<String>()).ok()?;
    match kind {
        "PRIVATE KEY" => KeyPair::from_pkcs8(&der).ok(),
        "RSA PRIVATE KEY" => KeyPair::from_der(&der).ok(),
        _ => None,
    }
}

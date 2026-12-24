use aws_lc_rs::hmac;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use serde_json::{Value, json};

use super::{Amounts, Login, ask, list, mac, optional};
use crate::error::Result;
use crate::outside::Outside;

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    // Seconds are what keys with a time-based nonce want, and the others take
    // any number that grows.
    let nonce = Timestamp::now().as_second();
    let mut all = list(&signed(outside, login, "/v1/balances", nonce).await?, "", "currency", &["amount"])?;
    let staked = signed(outside, login, "/v1/balances/staking", nonce + 1).await;
    all.extend(optional(staked.and_then(|a| list(&a, "", "currency", &["balance"])))?);
    Ok(all)
}

async fn signed(outside: &Outside, login: &Login, path: &str, nonce: i64) -> Result<Value> {
    let mut said = json!({ "request": path, "nonce": nonce });
    // A key for a whole group has to say which account it means.
    if login.key.starts_with("master-") {
        said["account"] = json!("primary");
    }
    let payload = STANDARD.encode(said.to_string());
    let signature = mac(hmac::HMAC_SHA384, login.secret.as_bytes(), payload.as_bytes());
    let request = outside
        .post(&format!("https://api.gemini.com{path}"))
        .header("content-type", "text/plain")
        .header("content-length", "0")
        .header("cache-control", "no-cache")
        .header("X-GEMINI-APIKEY", &login.key)
        .header("X-GEMINI-PAYLOAD", payload)
        .header("X-GEMINI-SIGNATURE", hex::encode(signature));
    ask(request).await
}

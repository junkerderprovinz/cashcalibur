use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use jiff::Timestamp;
use serde_json::{Value, json};

use super::{Amounts, Login, REFUSED, UNCLEAR, ask, number};
use crate::error::Result;
use crate::outside::Outside;
use crate::ways::Pages;

const HOST: &str = "api.coinbase.com";

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let mut all = vec![];
    let mut next = Some("/v2/accounts?limit=100".to_owned());
    let mut pages = Pages::default();
    while let Some(path) = next {
        let request = outside.get(&format!("https://{HOST}{path}")).bearer_auth(token(login, path.split('?').next().unwrap_or(&path))?);
        let answer = ask(request).await?;
        let accounts = answer["data"].as_array().ok_or(UNCLEAR)?;
        all.extend(accounts.iter().filter_map(|a| Some((a.pointer("/balance/currency")?.as_str()?.to_owned(), number(&a["balance"]["amount"])))));
        next = answer.pointer("/pagination/next_uri").and_then(Value::as_str).map(str::to_owned);
        if let Some(next) = &next {
            pages.turn(all.len(), next)?;
            // Right behind the host anything else could turn it into another one.
            if !next.starts_with('/') {
                return Err(UNCLEAR);
            }
        }
    }
    Ok(all)
}

/// Lets one request through and is good for two minutes.
fn token(login: &Login, path: &str) -> Result<String> {
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce)?;
    let now = Timestamp::now().as_second();
    let head = json!({ "alg": "ES256", "typ": "JWT", "kid": login.key, "nonce": hex::encode(nonce) });
    let body = json!({ "sub": login.key, "iss": "cdp", "nbf": now, "exp": now + 120, "uri": format!("GET {HOST}{path}") });
    let text = format!("{}.{}", URL_SAFE_NO_PAD.encode(head.to_string()), URL_SAFE_NO_PAD.encode(body.to_string()));
    let signature = pair(&login.secret).and_then(|p| p.sign(&SystemRandom::new(), text.as_bytes()).ok()).ok_or(REFUSED)?;
    Ok(format!("{text}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

/// Reads the private key out of its PEM text, in which copying may have turned
/// the line breaks into `\n`.
pub fn pair(pem: &str) -> Option<EcdsaKeyPair> {
    let text = pem.replace("\\n", "\n");
    let inside: String = text.lines().map(str::trim).filter(|line| !line.starts_with("-----")).collect();
    EcdsaKeyPair::from_private_key_der(&ECDSA_P256_SHA256_FIXED_SIGNING, &STANDARD.decode(inside).ok()?).ok()
}

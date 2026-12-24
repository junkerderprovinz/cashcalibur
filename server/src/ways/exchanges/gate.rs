use aws_lc_rs::{digest, hmac};
use jiff::Timestamp;
use serde_json::Value;

use super::{Amounts, Login, UNCLEAR, ask, list, mac, number, optional};
use crate::error::Result;
use crate::outside::Outside;

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    // A unified account shows its coins under spot as well, so only one counts.
    let mut all = optional(signed(outside, login, "/unified/accounts").await.and_then(|a| unified(&a)))?;
    if all.is_empty() {
        all = list(&signed(outside, login, "/spot/accounts").await?, "", "currency", &["available", "locked"])?;
    }
    all.extend(optional(signed(outside, login, "/earn/uni/lends").await.and_then(|a| list(&a, "", "currency", &["amount"])))?);
    Ok(all)
}

fn unified(answer: &Value) -> Result<Amounts> {
    let coins = answer["balances"].as_object().ok_or(UNCLEAR)?;
    Ok(coins.iter().map(|(sign, balance)| (sign.clone(), number(&balance["equity"]))).collect())
}

async fn signed(outside: &Outside, login: &Login, path: &str) -> Result<Value> {
    let at = Timestamp::now().as_second();
    let path = format!("/api/v4{path}");
    let nothing = hex::encode(digest::digest(&digest::SHA512, b""));
    let signature = mac(hmac::HMAC_SHA512, login.secret.as_bytes(), format!("GET\n{path}\n\n{nothing}\n{at}").as_bytes());
    let request = outside
        .get(&format!("https://api.gateio.ws{path}"))
        .header("KEY", &login.key)
        .header("Timestamp", at)
        .header("SIGN", hex::encode(signature))
        .header("accept", "application/json");
    ask(request).await
}

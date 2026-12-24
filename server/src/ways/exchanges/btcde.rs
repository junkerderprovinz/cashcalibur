//! Bitcoin.de. Its trade in euros runs over the bank account of the user, so it
//! holds coins only.

use serde_json::Value;

use super::{Amounts, Login, UNCLEAR, ask, millis, number};
use crate::error::Result;
use crate::outside::Outside;

const ACCOUNT: &str = "https://api.bitcoin.de/v4/account";
const MD5_OF_NOTHING: &str = "d41d8cd98f00b204e9800998ecf8427e";

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let nonce = millis();
    let text = format!("GET#{ACCOUNT}#{}#{nonce}#{MD5_OF_NOTHING}", login.key);
    let request = outside.get(ACCOUNT).header("X-API-KEY", &login.key).header("X-API-NONCE", nonce).header("X-API-SIGNATURE", login.hex256(&text));
    let answer = ask(request).await?;
    let coins = answer.pointer("/data/balances").and_then(Value::as_object).ok_or(UNCLEAR)?;
    Ok(coins.iter().map(|(sign, balance)| (sign.clone(), number(&balance["total_amount"]))).collect())
}

use serde_json::Value;

use super::{Amounts, Codes, Login, ask_coded, list, millis, optional};
use crate::error::Result;
use crate::outside::Outside;

/// Only errors have a code.
/// <https://github.com/binance/binance-spot-api-docs/blob/master/errors.md>
const CODES: Codes = Codes { field: "code", good: "null", busy: &["-1003"], down: &["-1001", "-1007", "-1008", "-1021"] };

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let get = |path, query| signed(outside, login, "GET", path, query);
    let mut all = list(&get("/api/v3/account", "omitZeroBalances=true&").await?, "/balances", "asset", &["free", "locked"])?;
    let funding = signed(outside, login, "POST", "/sapi/v1/asset/get-funding-asset", "").await;
    let flexible = get("/sapi/v1/simple-earn/flexible/position", "size=100&").await;
    let locked = get("/sapi/v1/simple-earn/locked/position", "size=100&").await;

    let flexible = optional(flexible.and_then(|a| list(&a, "/rows", "asset", &["totalAmount"])))?;
    // What lies in flexible earn is in the spot account a second time, as LDBTC.
    all.retain(|(sign, _)| !sign.strip_prefix("LD").is_some_and(|s| flexible.iter().any(|f| f.0 == s)));
    all.extend(flexible);
    all.extend(optional(funding.and_then(|a| list(&a, "", "asset", &["free", "locked", "freeze", "withdrawing"])))?);
    all.extend(optional(locked.and_then(|a| list(&a, "/rows", "asset", &["amount"])))?);
    Ok(all)
}

async fn signed(outside: &Outside, login: &Login, method: &str, path: &str, query: &str) -> Result<Value> {
    let query = format!("{query}timestamp={}", millis());
    let url = format!("https://api.binance.com{path}?{query}&signature={}", login.hex256(&query));
    let request = if method == "POST" { outside.post(&url) } else { outside.get(&url) };
    ask_coded(request.header("X-MBX-APIKEY", &login.key), &CODES).await
}

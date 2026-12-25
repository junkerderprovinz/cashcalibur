//! The exchange of Crypto.com. What lies in the app of the same name has no
//! interface.

use serde_json::{Value, json};

use super::{Amounts, Codes, Login, ask_coded, list, millis, optional};
use crate::error::Result;
use crate::outside::Outside;

/// <https://exchange-developer.crypto.com/exchange/v1/docs/api/rest-common-api-reference>
const CODES: Codes = Codes { field: "code", good: "0", busy: &["42901"], down: &["40102", "40801", "50001"] };

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let mut all = list(&signed(outside, login, "private/user-balance").await?, "/result/data/0/position_balances", "instrument_name", &["quantity"])?;
    let staked = signed(outside, login, "private/staking/get-staking-position").await;
    all.extend(optional(staked.and_then(|a| list(&a, "/result/data", "underlying_inst_name", &["staked_quantity"])))?);
    Ok(all)
}

async fn signed(outside: &Outside, login: &Login, method: &str) -> Result<Value> {
    let nonce = millis();
    let signature = login.hex256(&format!("{method}{nonce}{}{nonce}", login.key));
    let body = json!({ "id": nonce, "method": method, "api_key": login.key, "params": {}, "nonce": nonce, "sig": signature });
    ask_coded(outside.post(&format!("https://api.crypto.com/exchange/v1/{method}")).json(&body), &CODES).await
}

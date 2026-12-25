use serde_json::Value;

use super::{Amounts, Codes, Login, ask_coded, list, millis, optional};
use crate::error::Result;
use crate::outside::Outside;

/// <https://www.kucoin.com/docs-new/error-code/spot>
const CODES: Codes = Codes { field: "code", good: "200000", busy: &["429000"], down: &["400002", "500000"] };

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let mut all = list(&signed(outside, login, "/api/v1/accounts").await?, "/data", "currency", &["balance"])?;
    let earn = signed(outside, login, "/api/v1/earn/hold-assets?pageSize=500").await;
    all.extend(optional(earn.and_then(|a| list(&a, "/data/items", "currency", &["holdAmount"])))?);
    Ok(all)
}

async fn signed(outside: &Outside, login: &Login, path: &str) -> Result<Value> {
    let at = millis();
    let request = outside
        .get(&format!("https://api.kucoin.com{path}"))
        .header("KC-API-KEY", &login.key)
        .header("KC-API-SIGN", login.base256(&format!("{at}GET{path}")))
        .header("KC-API-TIMESTAMP", at)
        .header("KC-API-PASSPHRASE", login.base256(&login.passphrase))
        .header("KC-API-KEY-VERSION", "3");
    ask_coded(request, &CODES).await
}

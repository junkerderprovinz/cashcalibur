use jiff::Timestamp;
use serde_json::Value;

use super::{Amounts, Codes, Login, REFUSED, UNCLEAR, ask_coded, list, optional};
use crate::error::{Error, Result};
use crate::outside::Outside;

/// A key only works at the house of its region: the world, Europe and the USA.
const HOUSES: [&str; 3] = ["https://openapi.okx.com", "https://eea.okx.com", "https://us.okx.com"];

/// <https://www.okx.com/docs-v5/en/#error-code>
const CODES: Codes = Codes { field: "code", good: "0", busy: &["50011", "50013", "50040"], down: &["50001", "50004", "50026", "50046", "50102"] };

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    for house in HOUSES {
        match signed(outside, login, house, "/api/v5/account/balance").await {
            Err(Error::Upstream("access_refused")) => {}
            trading => return all(outside, login, house, trading?).await,
        }
    }
    Err(REFUSED)
}

async fn all(outside: &Outside, login: &Login, house: &str, trading: Value) -> Result<Amounts> {
    let get = |path| signed(outside, login, house, path);
    let mut all = list(&trading, "/data/0/details", "ccy", &["cashBal"])?;
    all.extend(optional(get("/api/v5/asset/balances").await.and_then(|a| list(&a, "/data", "ccy", &["bal"])))?);
    all.extend(optional(get("/api/v5/finance/savings/balance").await.and_then(|a| list(&a, "/data", "ccy", &["amt"])))?);
    all.extend(optional(get("/api/v5/finance/staking-defi/orders-active").await.and_then(|a| staked(&a)))?);
    Ok(all)
}

fn staked(answer: &Value) -> Result<Amounts> {
    let orders = answer["data"].as_array().ok_or(UNCLEAR)?;
    Ok(orders.iter().map(|o| list(o, "/investData", "ccy", &["amt"])).collect::<Result<Vec<_>>>()?.concat())
}

async fn signed(outside: &Outside, login: &Login, house: &str, path: &str) -> Result<Value> {
    let at = Timestamp::now().strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let request = outside
        .get(&format!("{house}{path}"))
        .header("OK-ACCESS-KEY", &login.key)
        .header("OK-ACCESS-SIGN", login.base256(&format!("{at}GET{path}")))
        .header("OK-ACCESS-TIMESTAMP", at)
        .header("OK-ACCESS-PASSPHRASE", &login.passphrase);
    ask_coded(request, &CODES).await
}

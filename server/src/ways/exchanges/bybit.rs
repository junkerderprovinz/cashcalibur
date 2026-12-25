use serde_json::Value;

use super::{Amounts, Codes, Login, ask_coded, list, millis, optional};
use crate::error::{Error, Result};
use crate::outside::Outside;

/// A key only works at the house where the account was opened.
const HOUSES: [&str; 2] = ["https://api.bybit.com", "https://api.bybit.eu"];
/// <https://bybit-exchange.github.io/docs/v5/error>
const CODES: Codes = Codes { field: "retCode", good: "0", busy: &["10006", "10018"], down: &["10000", "10002", "10016"] };
const WINDOW: &str = "10000";

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let trading = "/v5/account/wallet-balance?accountType=UNIFIED";
    let mut house = HOUSES[0];
    let mut answer = signed(outside, login, house, trading).await;
    if matches!(answer, Err(Error::Upstream("access_refused"))) {
        house = HOUSES[1];
        answer = signed(outside, login, house, trading).await;
    }
    let mut all = list(&answer?, "/result/list/0/coin", "coin", &["walletBalance"])?;
    for (path, place, sum) in [
        ("/v5/asset/transfer/query-account-coins-balance?accountType=FUND", "/result/balance", "walletBalance"),
        ("/v5/earn/position?category=FlexibleSaving", "/result/list", "amount"),
        ("/v5/earn/position?category=OnChain", "/result/list", "amount"),
    ] {
        all.extend(optional(signed(outside, login, house, path).await.and_then(|a| list(&a, place, "coin", &[sum])))?);
    }
    Ok(all)
}

async fn signed(outside: &Outside, login: &Login, house: &str, path: &str) -> Result<Value> {
    let at = millis();
    let query = path.split_once('?').map_or("", |p| p.1);
    let request = outside
        .get(&format!("{house}{path}"))
        .header("X-BAPI-API-KEY", &login.key)
        .header("X-BAPI-TIMESTAMP", at)
        .header("X-BAPI-RECV-WINDOW", WINDOW)
        .header("X-BAPI-SIGN", login.hex256(&format!("{at}{}{WINDOW}{query}", login.key)));
    ask_coded(request, &CODES).await
}

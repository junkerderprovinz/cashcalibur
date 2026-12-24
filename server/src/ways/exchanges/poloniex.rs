use super::{Amounts, Login, ask, list, millis};
use crate::error::Result;
use crate::outside::Outside;

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let at = millis();
    let request = outside
        .get("https://api.poloniex.com/accounts/balances")
        .header("key", &login.key)
        .header("signTimestamp", at)
        .header("signature", login.base256(&format!("GET\n/accounts/balances\nsignTimestamp={at}")));
    list(&ask(request).await?, "/0/balances", "currency", &["available", "hold"])
}

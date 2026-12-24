use serde_json::Value;

use super::{Amounts, Login, ask, list, millis, optional};
use crate::error::Result;
use crate::outside::Outside;

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let mut all = list(&signed(outside, login, "/v2/balance").await?, "", "symbol", &["available", "inOrder"])?;
    all.extend(optional(signed(outside, login, "/v2/stakingBalance").await.and_then(|a| list(&a, "", "symbol", &["amount"])))?);
    Ok(all)
}

async fn signed(outside: &Outside, login: &Login, path: &str) -> Result<Value> {
    let at = millis();
    let request = outside
        .get(&format!("https://api.bitvavo.com{path}"))
        .header("Bitvavo-Access-Key", &login.key)
        .header("Bitvavo-Access-Timestamp", at)
        .header("Bitvavo-Access-Signature", login.hex256(&format!("{at}GET{path}")));
    ask(request).await
}

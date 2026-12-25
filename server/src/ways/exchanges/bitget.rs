use serde_json::Value;

use super::{Amounts, Codes, Login, ask_coded, list, millis, optional};
use crate::error::{Error, Result};
use crate::outside::Outside;

/// <https://www.bitget.com/docs/uta/faq> names those that come while Bitget is
/// updated.
const CODES: Codes = Codes { field: "code", good: "00000", busy: &["429"], down: &["40008", "40015", "40725", "40808", "45001"] };

/// An account is either unified or classic, and each kind has its own
/// addresses.
pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let get = |path| signed(outside, login, path);
    let mut all;
    match get("/api/v3/account/assets").await {
        Ok(unified) => {
            all = list(&unified, "/data/assets", "coin", &["balance"])?;
            all.extend(optional(get("/api/v3/account/funding-assets").await.and_then(|a| list(&a, "/data", "coin", &["balance"])))?);
        }
        Err(Error::Upstream("access_refused")) => {
            all = list(&get("/api/v2/spot/account/assets").await?, "/data", "coin", &["available", "frozen", "locked"])?;
            all.extend(optional(get("/api/v2/account/funding-assets").await.and_then(|a| list(&a, "/data", "coin", &["available", "frozen"])))?);
            all.extend(optional(get("/api/v2/earn/account/assets").await.and_then(|a| list(&a, "/data", "coin", &["amount"])))?);
        }
        Err(e) => return Err(e),
    }
    Ok(all)
}

async fn signed(outside: &Outside, login: &Login, path: &str) -> Result<Value> {
    let at = millis();
    let request = outside
        .get(&format!("https://api.bitget.com{path}"))
        .header("ACCESS-KEY", &login.key)
        .header("ACCESS-SIGN", login.base256(&format!("{at}GET{path}")))
        .header("ACCESS-TIMESTAMP", at)
        .header("ACCESS-PASSPHRASE", &login.passphrase);
    ask_coded(request, &CODES).await
}

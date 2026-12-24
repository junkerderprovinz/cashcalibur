use super::{Amounts, Login, ask, list, millis};
use crate::error::Result;
use crate::outside::Outside;

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let (at, nonce) = (millis(), nonce()?);
    let text = format!("BITSTAMP {}POSTwww.bitstamp.net/api/v2/account_balances/{nonce}{at}v2", login.key);
    let request = outside
        .post("https://www.bitstamp.net/api/v2/account_balances/")
        .header("X-Auth", format!("BITSTAMP {}", login.key))
        .header("X-Auth-Signature", login.hex256(&text))
        .header("X-Auth-Nonce", nonce)
        .header("X-Auth-Timestamp", at)
        .header("X-Auth-Version", "v2")
        .header("content-length", "0");
    list(&ask(request).await?, "", "currency", &["total"])
}

/// Thirty-six characters in the shape of a UUID.
fn nonce() -> Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    let mut text = hex::encode(bytes);
    for at in [20, 16, 12, 8] {
        text.insert(at, '-');
    }
    Ok(text)
}

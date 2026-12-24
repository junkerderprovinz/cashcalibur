use aws_lc_rs::hmac;

use super::{Amounts, Login, UNCLEAR, ask, mac, number};
use crate::error::Result;
use crate::outside::Outside;

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let nonce = jiff::Timestamp::now().as_microsecond();
    let signature = mac(hmac::HMAC_SHA384, login.secret.as_bytes(), format!("/api/v2/auth/r/wallets{nonce}{{}}").as_bytes());
    let request = outside
        .post("https://api.bitfinex.com/v2/auth/r/wallets")
        .header("bfx-nonce", nonce)
        .header("bfx-apikey", &login.key)
        .header("bfx-signature", hex::encode(signature))
        .header("content-type", "application/json")
        .body("{}");
    let wallets = ask(request).await?;
    let wallets = wallets.as_array().ok_or(UNCLEAR)?;
    Ok(wallets.iter().filter_map(|w| Some((sign(w.get(1)?.as_str()?).to_owned(), w.get(2).map(number)?))).collect())
}

/// Bitfinex shortens names to three letters. The full list is public at
/// <https://api-pub.bitfinex.com/v2/conf/pub:map:currency:sym>.
fn sign(name: &str) -> &str {
    // F0 marks what is set aside as collateral.
    match name.strip_suffix("F0").unwrap_or(name) {
        "UST" => "USDT",
        "UDC" => "USDC",
        "EUT" => "EURT",
        "ALG" => "ALGO",
        "DSH" => "DASH",
        "WBT" => "WBTC",
        "LNX" => "BTC",
        "OPX" => "OP",
        "ETH2X" | "ETH2P" | "ETH2R" | "ETH2U" => "ETH",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn short_names_and_collateral_are_the_same_coins() {
        assert_eq!(["USTF0", "ETH2X", "BTC", "DSH"].map(super::sign), ["USDT", "ETH", "BTC", "DASH"]);
    }
}

use aws_lc_rs::hmac;
use serde_json::Value;

use super::{Amounts, BUSY, DOWN, Login, REFUSED, UNCLEAR, accept, mac, number};
use crate::error::{Error, Result};
use crate::outside::{self, Outside};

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
    let response = outside::reach(request).await?;
    let status = response.status();
    let answer: Value = outside::read(response).await.unwrap_or_default();
    if status == 500 {
        return Err(refusal(&answer));
    }
    accept(status)?;
    let wallets = answer.as_array().ok_or(UNCLEAR)?;
    Ok(wallets.iter().filter_map(|w| Some((sign(w.get(1)?.as_str()?).to_owned(), w.get(2).map(number)?))).collect())
}

/// Whatever is wrong comes with a 500, a wrong key as well, as in
/// `["error", 10100, "apikey: invalid"]`. The numbers are listed at
/// <https://docs.bitfinex.com/docs/abbreviations-glossary>.
fn refusal(answer: &Value) -> Error {
    match (answer[1].as_i64(), answer[2].as_str()) {
        (Some(10100..=10114), _) => REFUSED,
        // A key that may not read has the number of any other error.
        (_, Some(text)) if text.contains("permission") => REFUSED,
        (Some(11010), _) => BUSY,
        _ => DOWN,
    }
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

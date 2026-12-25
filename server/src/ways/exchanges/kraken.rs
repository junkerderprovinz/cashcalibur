use aws_lc_rs::{digest, hmac};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use super::{Amounts, BUSY, DOWN, Login, REFUSED, UNCLEAR, ask, mac, millis, number};
use crate::error::Result;
use crate::outside::Outside;

const PATH: &str = "/0/private/Balance";

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let nonce = millis().to_string();
    // Without the version Bitcoin comes as XXBT.
    let body = format!("nonce={nonce}&assetVersion=1");
    let signature = signature(&login.secret, PATH, &nonce, &body).ok_or(REFUSED)?;
    let request = outside
        .post(&format!("https://api.kraken.com{PATH}"))
        .header("API-Key", &login.key)
        .header("API-Sign", signature)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body);
    let answer = ask(request).await?;
    match answer.pointer("/error/0").and_then(Value::as_str) {
        None => {}
        Some(e) if e.starts_with("EService") => return Err(DOWN),
        Some(e) if e.contains("Rate limit") || e.contains("Too many") => return Err(BUSY),
        Some(e) => {
            tracing::warn!("Kraken answered {e}");
            return Err(REFUSED);
        }
    }
    let coins = answer["result"].as_object().ok_or(UNCLEAR)?;
    Ok(coins.iter().map(|(name, amount)| (sign(name).to_owned(), number(amount))).collect())
}

/// What is staked has an ending, such as `ETH.F`, or `DOT28.S` when it is bound
/// for 28 days.
fn sign(name: &str) -> &str {
    let (whole, bare) = name.split_once('.').map_or((name, name), |(sign, _)| (sign, sign.trim_end_matches(|c: char| c.is_ascii_digit())));
    match (whole, bare) {
        // Kraken left the first Terra chain its signs. Everywhere else LUNA is
        // the second one.
        // <https://support.kraken.com/articles/6548163943956-luna-and-ust-updates-on-kraken->
        ("LUNA2", _) => "LUNA",
        (_, "LUNA") => "LUNC",
        (_, "UST") => "USTC",
        _ => bare,
    }
}

fn signature(secret: &str, path: &str, nonce: &str, body: &str) -> Option<String> {
    let mut text = path.as_bytes().to_vec();
    text.extend(digest::digest(&digest::SHA256, format!("{nonce}{body}").as_bytes()).as_ref());
    Some(STANDARD.encode(mac(hmac::HMAC_SHA512, &decoded(secret)?, &text)))
}

pub fn decoded(secret: &str) -> Option<Vec<u8>> {
    STANDARD.decode(secret).ok()
}

#[cfg(test)]
mod tests {
    /// The example from Kraken's documentation.
    #[test]
    fn the_signature_is_the_documented_one() {
        let secret = "kQH5HW/8p1uGOVjbgWA7FunAmGO8lsSUXNsu3eow76sz84Q18fWxnyRzBHCd3pd5nE9qa99HAZtuZuj6F1huXg==";
        let body = "nonce=1616492376594&ordertype=limit&pair=XBTUSD&price=37500&type=buy&volume=1.25";
        let signature = super::signature(secret, "/0/private/AddOrder", "1616492376594", body);
        assert_eq!(signature.unwrap(), "4/dpxb3iT4tp/ZCVEwSnEsLxx0bqyhLpdfOpc6fn7OR8+UClSV5n9E6aSS8MPtnRfp32bAb0nmbRn6H8ndwLUQ==");
    }
}

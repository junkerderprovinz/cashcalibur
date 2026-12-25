//! Exchanges for coins. Each is asked with a key of the user that only has to
//! read.

mod binance;
mod bitfinex;
mod bitget;
mod bitpanda;
mod bitstamp;
mod bitvavo;
mod btcde;
mod bybit;
mod coinbase;
mod crypto_com;
mod gate;
mod gemini;
mod htx;
mod kraken;
mod kucoin;
mod okx;
mod poloniex;

use aws_lc_rs::hmac;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use reqwest::{RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Delivered, Delivery, Fields, typed};
use crate::error::{Error, Result};
use crate::outside::{self, Outside};

const REFUSED: Error = Error::Upstream("access_refused");
const BUSY: Error = Error::Upstream("service_busy");
const DOWN: Error = Error::Upstream("service_down");
const UNCLEAR: Error = Error::Upstream("service_unclear");

/// Signs and pieces, still under the names the exchange has for them.
type Amounts = Vec<(String, f64)>;

#[derive(Serialize, Deserialize)]
struct Login {
    key: String,
    secret: String,
    passphrase: String,
    /// What the account is called when it comes in for the first time.
    name: String,
}

const WAYS: [&str; 17] = [
    "binance",
    "bitfinex",
    "bitget",
    "bitpanda",
    "bitstamp",
    "bitvavo",
    "btcde",
    "bybit",
    "coinbase",
    "crypto_com",
    "gate",
    "gemini",
    "htx",
    "kraken",
    "kucoin",
    "okx",
    "poloniex",
];

/// Whether a delivery leaves open whose it is. The accounts of an exchange are
/// called the same for everybody, so only the key tells two users apart.
pub fn nameless(way: &str) -> bool {
    WAYS.contains(&way)
}

pub fn open(way: &str, fields: &Fields) -> Result<Value> {
    if !WAYS.contains(&way) {
        return Err(Error::Invalid("way_unknown"));
    }
    let secret = if way == "bitpanda" { "" } else { typed(fields, "secret")? };
    let usable = match way {
        "coinbase" => coinbase::pair(secret).is_some(),
        "kraken" => kraken::decoded(secret).is_some(),
        _ => true,
    };
    if !usable {
        return Err(Error::Invalid("secret_wrong"));
    }
    let passphrase = if matches!(way, "bitget" | "kucoin" | "okx") { typed(fields, "passphrase")? } else { "" };
    let name = typed(fields, "name").unwrap_or("Krypto");
    Ok(json!({ "key": typed(fields, "key")?, "secret": secret, "passphrase": passphrase, "name": name }))
}

pub async fn fetch(outside: &Outside, way: &str, access: &Value) -> Result<Delivery> {
    let login = Login::deserialize(access)?;
    let amounts = match way {
        "binance" => binance::balances(outside, &login).await?,
        "bitfinex" => bitfinex::balances(outside, &login).await?,
        "bitget" => bitget::balances(outside, &login).await?,
        "bitpanda" => return bitpanda::fetch(outside, &login).await,
        "bitstamp" => bitstamp::balances(outside, &login).await?,
        "bitvavo" => bitvavo::balances(outside, &login).await?,
        "btcde" => btcde::balances(outside, &login).await?,
        "bybit" => bybit::balances(outside, &login).await?,
        "coinbase" => coinbase::balances(outside, &login).await?,
        "crypto_com" => crypto_com::balances(outside, &login).await?,
        "gate" => gate::balances(outside, &login).await?,
        "gemini" => gemini::balances(outside, &login).await?,
        "htx" => htx::balances(outside, &login).await?,
        "kraken" => kraken::balances(outside, &login).await?,
        "kucoin" => kucoin::balances(outside, &login).await?,
        "okx" => okx::balances(outside, &login).await?,
        "poloniex" => poloniex::balances(outside, &login).await?,
        _ => return Err(Error::Invalid("way_unknown")),
    };
    Ok(Delivery { accounts: vec![login.account(amounts)], ..Delivery::default() })
}

impl Login {
    fn account(&self, amounts: Amounts) -> Delivered {
        let coins = amounts.into_iter().map(|(name, amount)| (sign(&name), amount)).collect();
        Delivered { reference: "coins".into(), name: self.name.clone(), kind: Some("krypto"), coins: Some(coins), ..Delivered::default() }
    }

    fn hex256(&self, text: &str) -> String {
        hex::encode(mac(hmac::HMAC_SHA256, self.secret.as_bytes(), text.as_bytes()))
    }

    fn base256(&self, text: &str) -> String {
        STANDARD.encode(mac(hmac::HMAC_SHA256, self.secret.as_bytes(), text.as_bytes()))
    }
}

/// The sign a coin is known by outside of the exchange.
fn sign(name: &str) -> String {
    let name = name.to_uppercase();
    match name.as_str() {
        "XBT" => "BTC",
        "XDG" => "DOGE",
        "IOT" => "IOTA",
        "ETH2" => "ETH",
        // These coins were renamed, and not every exchange follows.
        "MATIC" => "POL",
        "RNDR" => "RENDER",
        "TON" => "GRAM",
        _ => return name,
    }
    .to_owned()
}

fn mac(algorithm: hmac::Algorithm, secret: &[u8], text: &[u8]) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(algorithm, secret), text).as_ref().to_vec()
}

fn millis() -> i64 {
    Timestamp::now().as_millisecond()
}

/// Sends a signed request. Apart from the key it is always the same, so that is
/// what an exchange objects to.
async fn ask(request: RequestBuilder) -> Result<Value> {
    let response = outside::reach(request).await?;
    accept(response.status())?;
    response.json().await.map_err(|_| UNCLEAR)
}

fn accept(status: StatusCode) -> Result {
    match status.as_u16() {
        200..=299 => Ok(()),
        418 | 429 => Err(BUSY),
        400..=499 => Err(REFUSED),
        _ => Err(DOWN),
    }
}

/// How an exchange says in the body how it went.
struct Codes {
    field: &'static str,
    good: &'static str,
    busy: &'static [&'static str],
    /// Errors that pass by themselves, such as a timeout inside the exchange.
    down: &'static [&'static str],
}

/// Reads the code before the status, since some exchanges send a timeout with
/// the status of a wrong key, or with a 200.
async fn ask_coded(request: RequestBuilder, codes: &Codes) -> Result<Value> {
    let response = outside::reach(request).await?;
    let status = response.status();
    let Ok(answer) = response.json::<Value>().await else {
        accept(status)?;
        return Err(UNCLEAR);
    };
    let code = answer[codes.field].as_str().map_or_else(|| answer[codes.field].to_string(), str::to_owned);
    match code.as_str() {
        c if codes.busy.contains(&c) => Err(BUSY),
        c if codes.down.contains(&c) => Err(DOWN),
        c if status.is_success() && c == codes.good => Ok(answer),
        _ => {
            accept(status)?;
            tracing::warn!("an exchange answered {code}");
            Err(REFUSED)
        }
    }
}

/// What a key may not see, or an account does not have, counts as nothing. A
/// service that is down does not, or the coins there would be gone for a while.
fn optional(amounts: Result<Amounts>) -> Result<Amounts> {
    match amounts {
        Err(Error::Upstream("access_refused")) => Ok(vec![]),
        other => other,
    }
}

/// Reads the list at `place`, where `sums` are the fields that make up an amount.
fn list(answer: &Value, place: &str, name: &str, sums: &[&str]) -> Result<Amounts> {
    let rows = answer.pointer(place).and_then(Value::as_array).ok_or(UNCLEAR)?;
    Ok(rows.iter().filter_map(|row| Some((row[name].as_str()?.to_owned(), sums.iter().map(|s| number(&row[*s])).sum()))).collect())
}

fn number(value: &Value) -> f64 {
    value.as_str().map_or_else(|| value.as_f64(), |text| text.parse().ok()).unwrap_or(0.0)
}

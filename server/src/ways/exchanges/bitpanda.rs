//! Bitpanda, where coins, shares, funds and metals lie side by side.

use jiff::Timestamp;
use reqwest::RequestBuilder;
use serde_json::Value;

use super::{Amounts, Login, UNCLEAR, ask, number};
use crate::calendar::day_of;
use crate::error::Result;
use crate::outside::Outside;
use crate::ways::{Delivered, Delivery, Holding};

/// What the values of a portfolio are in unless one asks for something else.
const CURRENCY: &str = "EUR";

pub async fn fetch(outside: &Outside, login: &Login) -> Result<Delivery> {
    let get = |path: &str| -> RequestBuilder { outside.get(&format!("https://api.public.bitpanda.com/v1/{path}")).header("x-api-key", &login.key) };
    let portfolio = rows(ask(get("portfolio")).await?)?;
    let mut assets = vec![];
    let ids: Vec<&str> = portfolio.iter().filter_map(|p| p["asset_id"].as_str()).collect();
    for ids in ids.chunks(50) {
        assets.extend(rows(ask(get("assets").query(&[("id", ids.join(",").as_str()), ("page_size", "50")])).await?)?);
    }
    let currencies = rows(ask(get("currencies")).await?)?;
    let key = ask(get("api-keys/current")).await?;

    let mut coins: Amounts = vec![];
    let mut holdings = vec![];
    for position in &portfolio {
        let amount = number(&position["balance"]["value"]);
        if let Some(currency) = currencies.iter().find(|c| c["id"] == position["currency_id"]) {
            coins.push((currency["symbol"].as_str().ok_or(UNCLEAR)?.to_owned(), amount));
        } else if let Some(asset) = assets.iter().find(|a| a["id"] == position["asset_id"]) {
            let symbol = asset["symbol"].as_str().ok_or(UNCLEAR)?;
            if is_coin(asset) {
                coins.push((symbol.to_owned(), amount));
            } else if amount > 0.0 {
                let paid = number(&position["average_buy_price"]["value"]);
                holdings.push(Holding {
                    // Metals have no ISIN.
                    isin: asset["isin"].as_str().filter(|i| !i.is_empty()).unwrap_or(symbol).to_owned(),
                    name: asset["name"].as_str().unwrap_or(symbol).to_owned(),
                    pieces: amount,
                    price: Some(number(&position["currency_balance"]["value"]) / amount),
                    paid: (paid > 0.0).then_some(paid),
                });
            }
        }
    }
    let shares = Delivered {
        reference: "shares".into(),
        name: "Depot".into(),
        kind: Some("depot"),
        currency: CURRENCY.into(),
        holdings: Some(holdings),
        ..Delivered::default()
    };
    let valid_until = key.pointer("/data/expires_at").and_then(Value::as_str).and_then(|at| at.parse::<Timestamp>().ok()).map(day_of);
    Ok(Delivery { accounts: vec![login.account(coins), shares], valid_until, ..Delivery::default() })
}

fn rows(mut answer: Value) -> Result<Vec<Value>> {
    match answer["data"].take() {
        Value::Array(rows) => Ok(rows),
        _ => Err(UNCLEAR),
    }
}

/// The documentation spells the kinds of assets in more than one way.
fn is_coin(asset: &Value) -> bool {
    let kind = format!("{} {}", asset["type"], asset["group"]).to_lowercase();
    asset["isin"].as_str().is_none_or(str::is_empty) && ["crypto", "coin", "token"].iter().any(|word| kind.contains(word))
}

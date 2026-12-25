//! Lunch Flow, one key for banks from many countries.

use jiff::civil::Date;
use reqwest::StatusCode;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Delivered, Delivery, Holding, Reach, secret, standing, titled};
use crate::error::{Error, Result};
use crate::import::in_cents;
use crate::intake::{Entry, Statement};
use crate::outside::{self, Outside};

const API: &str = "https://www.lunchflow.app/api/v1";

/// The bank wants a new login first.
const EXPIRED: Error = Error::Upstream("access_expired");

#[derive(Deserialize)]
struct Accounts {
    accounts: Vec<Account>,
}

#[derive(Deserialize)]
struct Account {
    id: i64,
    name: String,
    institution_name: String,
    status: Option<String>,
}

#[derive(Deserialize)]
struct Transactions {
    transactions: Vec<Transaction>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transaction {
    id: Option<String>,
    amount: f64,
    date: Date,
    merchant: Option<String>,
    description: Option<String>,
    is_pending: Option<bool>,
}

#[derive(Deserialize)]
struct Balance {
    balance: Money,
}

#[derive(Deserialize)]
struct Money {
    amount: f64,
    currency: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Holdings {
    holdings: Vec<Position>,
    total_value: f64,
}

#[derive(Deserialize)]
struct Position {
    security: Security,
    quantity: f64,
    price: Option<f64>,
    currency: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Security {
    name: Option<String>,
    ticker_symbol: Option<String>,
    isin: Option<String>,
}

pub async fn fetch(outside: &Outside, access: &Value, reach: &Reach) -> Result<Delivery> {
    let key = secret(access, "key");
    let list: Accounts = outside::json(outside.get(&format!("{API}/accounts")).header("x-api-key", key)).await?;
    let several = list.accounts.iter().any(|a| a.institution_name != list.accounts[0].institution_name);
    let mut delivery = Delivery { listed: Some(list.accounts.iter().map(|a| a.id.to_string()).collect()), ..Delivery::default() };
    for account in list.accounts {
        let since = reach.since(&account.id.to_string(), None)?;
        let active = account.status.as_deref().is_none_or(|s| s == "ACTIVE");
        delivery.add(if active { delivered(outside, key, &account, since, several).await } else { Err(EXPIRED) })?;
    }
    delivery.checked()
}

async fn delivered(outside: &Outside, key: &str, account: &Account, since: Option<Date>, several: bool) -> Result<Delivered> {
    let from = since.map(|day| ("from", day.to_string()));
    let list: Option<Transactions> = get(outside, key, &format!("{}/transactions", account.id), from.as_slice()).await?;
    let balance: Option<Balance> = get(outside, key, &format!("{}/balance", account.id), &[]).await?;
    let Some((list, balance)) = list.zip(balance.map(|b| b.balance)) else { return Err(EXPIRED) };
    let holdings: Option<Holdings> = get(outside, key, &format!("{}/holdings", account.id), &[]).await?;
    let entries: Vec<Entry> = list.transactions.into_iter().filter(|t| t.is_pending != Some(true)).map(entry).collect();
    let cash = balance.amount - holdings.as_ref().map_or(0.0, |h| h.total_value);
    let mut new = Delivered {
        reference: account.id.to_string(),
        name: titled(&account.institution_name, &account.name, several),
        kind: holdings.as_ref().map(|_| "depot"),
        currency: balance.currency,
        statement: Statement { balance: standing(&entries, in_cents(cash)), entries, ..Statement::default() },
        holdings: holdings.as_ref().map(|_| vec![]),
        ..Delivered::default()
    };
    for position in holdings.into_iter().flat_map(|h| h.holdings) {
        let currency = position.currency.clone();
        if let Some(holding) = holding(position) {
            new.lay(&currency).push(holding);
        }
    }
    Ok(new)
}

fn entry(t: Transaction) -> Entry {
    let (merchant, about) = (t.merchant.filter(|m| !m.is_empty()), t.description.unwrap_or_default());
    let (payee, purpose) = merchant.map_or_else(|| (about.clone(), String::new()), |m| (m, about.clone()));
    Entry { day: t.date, payee, purpose, amount: in_cents(t.amount), reference: t.id, ..Entry::default() }
}

fn holding(p: Position) -> Option<Holding> {
    let sign = p.security.isin.or(p.security.ticker_symbol).or(p.security.name.clone())?;
    // Whether the cost is that of one piece or of all differs between the services behind it.
    Some(Holding { name: p.security.name.unwrap_or_else(|| sign.clone()), isin: sign, pieces: p.quantity, price: p.price, paid: None })
}

/// The service answers 400 when a bank wants a new login and 501 where it has
/// no holdings to offer.
async fn get<T: DeserializeOwned>(outside: &Outside, key: &str, path: &str, query: &[(&str, String)]) -> Result<Option<T>> {
    let response = outside::reach(outside.get(&format!("{API}/accounts/{path}")).query(query).header("x-api-key", key)).await?;
    if matches!(response.status(), StatusCode::BAD_REQUEST | StatusCode::NOT_IMPLEMENTED) {
        return Ok(None);
    }
    outside::read(outside::accept(response)?).await.map(Some)
}

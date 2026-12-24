//! SimpleFIN Bridge for banks in the USA and Canada.

use jiff::Timestamp;
use jiff::civil::Date;
use reqwest::{Method, Url};
use serde::Deserialize;
use serde_json::Value;

use super::{Delivered, Delivery, Fields, typed};
use crate::calendar::{day_of, start_of};
use crate::error::{Error, Result};
use crate::import::decimal;
use crate::intake::{Entry, Statement};
use crate::outside::{self, Outside};

#[derive(Deserialize)]
struct Set {
    #[serde(default)]
    connections: Vec<Connection>,
    accounts: Vec<Account>,
}

#[derive(Deserialize)]
struct Connection {
    conn_id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Account {
    id: String,
    name: String,
    #[serde(rename = "conn_id")]
    connection: Option<String>,
    currency: String,
    balance: String,
    balance_date: i64,
    #[serde(default)]
    transactions: Vec<Transaction>,
}

#[derive(Deserialize)]
struct Transaction {
    id: String,
    posted: i64,
    amount: String,
    description: String,
    #[serde(default)]
    pending: bool,
}

/// A setup token is the address, in base64, that hands out the real access
/// once.
pub async fn open(outside: &Outside, fields: &Fields) -> Result<Value> {
    let wrong = || Error::Invalid("token_wrong");
    let claim = decode(typed(fields, "token")?).ok_or_else(wrong)?;
    let claim = outside.typed(Method::POST, &claim).map_err(|_| wrong())?;
    let access = outside::text(claim.header("content-length", "0")).await?;
    Ok(Value::String(access.trim().to_owned()))
}

fn decode(token: &str) -> Option<String> {
    use base64::Engine;
    String::from_utf8(base64::engine::general_purpose::STANDARD.decode(token).ok()?).ok()
}

pub async fn fetch(outside: &Outside, access: &Value, since: Option<Date>) -> Result<Delivery> {
    let mut url = Url::parse(access.as_str().unwrap_or_default()).map_err(|_| Error::Upstream("access_refused"))?;
    let (user, password) = (url.username().to_owned(), url.password().map(str::to_owned));
    // The credentials go into a header instead of an address that may be logged.
    let _ = (url.set_username(""), url.set_password(None));
    let since = since.map_or(0, |day| start_of(day).as_second());
    let query = [("version", "2".to_owned()), ("start-date", since.to_string())];
    let request = outside.typed(Method::GET, &format!("{}/accounts", url.as_str().trim_end_matches('/'))).map_err(|_| Error::Upstream("access_refused"))?;
    let set: Set = outside::json(request.query(&query).basic_auth(user, password)).await?;
    let accounts = set.accounts.into_iter().map(|a| delivered(a, &set.connections)).collect();
    Ok(Delivery { accounts, ..Delivery::default() })
}

fn delivered(account: Account, connections: &[Connection]) -> Delivered {
    let entries = account
        .transactions
        .into_iter()
        .filter(|t| !t.pending && t.posted > 0)
        .filter_map(|t| Some(Entry { day: day(t.posted)?, payee: t.description, amount: decimal(&t.amount)?, reference: Some(t.id), ..Entry::default() }));
    let entries = entries.collect();
    let balance = day(account.balance_date).zip(decimal(&account.balance));
    // Several banks can hang on one token, and all of them have a Checking.
    let bank = connections.iter().find(|c| connections.len() > 1 && Some(&c.conn_id) == account.connection.as_ref());
    Delivered {
        reference: account.id,
        name: bank.map_or(account.name.clone(), |b| format!("{} {}", b.name, account.name)),
        currency: account.currency,
        statement: Statement { entries, balance, ..Statement::default() },
        ..Delivered::default()
    }
}

fn day(seconds: i64) -> Option<Date> {
    Timestamp::from_second(seconds).ok().map(day_of)
}

//! Pluggy for banks in Brazil and the rest of South America.

use jiff::Timestamp;
use jiff::civil::Date;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Delivered, Delivery, Holding, Pages, Reach, day_in, secret, standing};
use crate::calendar::{day_of, days_later};
use crate::error::Result;
use crate::import::in_cents;
use crate::intake::{Entry, Statement};
use crate::outside::{self, Outside};

const API: &str = "https://api.pluggy.ai";

/// A purchase by card stays pending until its bill closes and then arrives
/// with the day it was made.
const BILL: i32 = 60;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Key {
    api_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    status: String,
    consent_expires_at: Option<Timestamp>,
    connector: Connector,
}

#[derive(Deserialize)]
struct Connector {
    name: String,
}

#[derive(Deserialize)]
struct Page<T> {
    results: Vec<T>,
    /// The query of the next page.
    next: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    subtype: String,
    name: String,
    marketing_name: Option<String>,
    balance: f64,
    currency_code: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transaction {
    id: String,
    provider_id: Option<String>,
    description: String,
    amount: f64,
    amount_in_account_currency: Option<f64>,
    date: Timestamp,
    #[serde(rename = "type")]
    kind: String,
    status: Option<String>,
    payment_data: Option<Payment>,
    merchant: Option<Party>,
}

#[derive(Deserialize)]
struct Payment {
    payer: Option<Party>,
    receiver: Option<Party>,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct Party {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Investment {
    id: String,
    name: String,
    code: Option<String>,
    isin: Option<String>,
    balance: f64,
    currency_code: String,
    quantity: Option<f64>,
    amount_original: Option<f64>,
}

pub async fn fetch(outside: &Outside, access: &Value, reach: &Reach) -> Result<Delivery> {
    let login = json!({ "clientId": secret(access, "client"), "clientSecret": secret(access, "secret") });
    let Key { api_key: key } = outside::json(outside.post(&format!("{API}/auth")).json(&login)).await?;
    let id = secret(access, "item");
    let item: Item = outside::json(outside.get(&format!("{API}/items/{id}")).header("X-API-KEY", &key)).await?;
    let mut delivery = Delivery {
        valid_until: item.consent_expires_at.map(day_of),
        trouble: match item.status.as_str() {
            "LOGIN_ERROR" | "WAITING_USER_INPUT" | "WAITING_USER_ACTION" => Some("access_expired"),
            // The service itself could not get anything new from the bank.
            "OUTDATED" => Some("service_down"),
            _ => None,
        },
        ..Delivery::default()
    };
    let of_item = [("itemId", id.to_owned())];
    let accounts: Vec<Account> = all(outside, &key, "/accounts", &of_item).await?;
    let gaps = delivery.trouble.is_some();
    delivery.listed = (!gaps).then(|| accounts.iter().map(|a| a.id.clone()).chain([depot_of(id)]).collect());
    for account in accounts {
        let card = account.kind == "CREDIT";
        let mut query = vec![("accountId", account.id.clone())];
        query.extend(reach.since(&account.id, None)?.map(|day| ("dateFrom", days_later(day, if card { -BILL } else { 0 }).to_string())));
        let list: Result<Vec<Transaction>> = all(outside, &key, "/v2/transactions", &query).await;
        delivery.add(list.map(|list| Delivered { gaps, ..delivered(account, list, card) }))?;
    }
    let investments: Result<Vec<Investment>> = all(outside, &key, "/v2/investments", &of_item).await;
    if let Some(depot) = investments.map(|list| depot(id, item.connector.name, list)).transpose() {
        delivery.add(depot)?;
    }
    delivery.checked()
}

fn depot_of(item: &str) -> String {
    format!("{item} depot")
}

fn delivered(account: Account, list: Vec<Transaction>, card: bool) -> Delivered {
    let (pending, booked): (Vec<_>, Vec<_>) = list.into_iter().partition(|t| t.status.as_deref() == Some("PENDING"));
    let entries: Vec<Entry> = booked.into_iter().map(entry).collect();
    // The balance of a card is what is owed, with the open bill in it.
    let balance = if card { -in_cents(account.balance) - pending.iter().map(signed).sum::<i64>() } else { in_cents(account.balance) };
    Delivered {
        reference: account.id,
        name: account.marketing_name.filter(|n| !n.is_empty()).unwrap_or(account.name),
        kind: match account.subtype.as_str() {
            "CHECKING_ACCOUNT" => Some("giro"),
            "SAVINGS_ACCOUNT" => Some("sparen"),
            _ => None,
        },
        sort: card.then_some("kreditkarte"),
        currency: account.currency_code,
        statement: Statement { balance: standing(&entries, balance), entries, ..Statement::default() },
        ..Delivered::default()
    }
}

/// Banks and cards disagree on the sign of an amount, the type is always from
/// the view of the holder.
fn signed(t: &Transaction) -> i64 {
    let amount = in_cents(t.amount_in_account_currency.unwrap_or(t.amount)).abs();
    if t.kind == "DEBIT" { -amount } else { amount }
}

fn entry(t: Transaction) -> Entry {
    let amount = signed(&t);
    let (other, reason) = t.payment_data.map_or((None, None), |p| (if amount < 0 { p.receiver } else { p.payer }, p.reason));
    let name = [t.merchant, other].into_iter().flatten().find_map(|p| p.name.filter(|n| !n.is_empty()));
    let purpose = reason.unwrap_or_else(|| if name.is_some() { t.description.clone() } else { String::new() });
    Entry {
        day: local_day(t.date),
        payee: name.unwrap_or(t.description),
        purpose,
        amount,
        // The other id can change when the bank delivers a booking again.
        reference: Some(t.provider_id.unwrap_or(t.id)),
        ..Entry::default()
    }
}

/// A bank that knows no time sends midnight, and that is not the evening
/// before in Brazil.
fn local_day(at: Timestamp) -> Date {
    day_in(if at.as_second() % 86_400 == 0 { "UTC" } else { "America/Sao_Paulo" }, at)
}

/// All investments of a bank make one account.
fn depot(item: &str, bank: String, investments: Vec<Investment>) -> Option<Delivered> {
    let currency = investments.first()?.currency_code.clone();
    let mut depot = Delivered { reference: depot_of(item), name: bank, kind: Some("depot"), currency, holdings: Some(vec![]), ..Delivered::default() };
    for i in investments.into_iter().filter(|i| i.balance > 0.0) {
        let pieces = i.quantity.filter(|q| *q > 0.0).unwrap_or(1.0);
        depot.lay(&i.currency_code).push(Holding {
            isin: i.isin.or(i.code).unwrap_or(i.id),
            name: i.name,
            pieces,
            price: Some(i.balance / pieces),
            paid: i.amount_original.map(|a| a / pieces),
        });
    }
    Some(depot)
}

async fn all<T: DeserializeOwned>(outside: &Outside, key: &str, path: &str, query: &[(&str, String)]) -> Result<Vec<T>> {
    let mut page: Page<T> = outside::json(outside.get(&format!("{API}{path}")).query(query).header("X-API-KEY", key)).await?;
    let mut list = page.results;
    let mut pages = Pages::default();
    while let Some(next) = page.next {
        pages.turn(list.len(), &next)?;
        page = outside::json(outside.get(&format!("{API}{path}{next}")).header("X-API-KEY", key)).await?;
        list.extend(page.results);
    }
    Ok(list)
}

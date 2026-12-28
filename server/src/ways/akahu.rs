//! Akahu for banks in New Zealand, with a personal app.

use jiff::Timestamp;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Delivered, Delivery, Pages, Reach, day_in, secret, standing, titled};
use crate::error::Result;
use crate::import::in_cents;
use crate::intake::{Entry, Statement};
use crate::outside::{self, Outside};

const API: &str = "https://api.akahu.io/v1";
const ZONE: &str = "Pacific/Auckland";

#[derive(Deserialize)]
struct Items<T> {
    items: Vec<T>,
    #[serde(default)]
    cursor: Cursor,
}

#[derive(Deserialize, Default)]
struct Cursor {
    next: Option<String>,
}

#[derive(Deserialize)]
struct Account {
    #[serde(rename = "_id")]
    id: String,
    name: String,
    status: String,
    #[serde(rename = "type")]
    kind: String,
    formatted_account: Option<String>,
    connection: Bank,
    balance: Option<Balance>,
}

#[derive(Deserialize)]
struct Bank {
    name: String,
}

#[derive(Deserialize)]
struct Balance {
    current: f64,
    currency: String,
}

#[derive(Deserialize)]
struct Transaction {
    #[serde(rename = "_id")]
    id: String,
    #[serde(rename = "_account")]
    account: String,
    date: Timestamp,
    description: String,
    amount: f64,
    merchant: Option<Merchant>,
    #[serde(default)]
    meta: Meta,
}

#[derive(Deserialize)]
struct Merchant {
    name: String,
}

#[derive(Deserialize, Default)]
struct Meta {
    particulars: Option<String>,
    code: Option<String>,
    reference: Option<String>,
    other_account: Option<String>,
}

pub async fn fetch(outside: &Outside, access: &Value, reach: &Reach) -> Result<Delivery> {
    let mut list = get::<Items<Account>>(outside, access, "accounts", &[]).await?.items;
    list.retain(|a| a.kind != "REWARDS");
    let listed: Vec<String> = list.iter().map(|a| a.id.clone()).collect();
    let since = reach.earliest(listed.iter().map(String::as_str))?;
    let mut transactions: Vec<Transaction> = vec![];
    let start = since.map(|day| ("start", day.to_string()));
    let mut cursor = None;
    let mut pages = Pages::default();
    loop {
        let query: Vec<_> = start.clone().into_iter().chain(cursor.map(|c| ("cursor", c))).collect();
        let page: Items<Transaction> = get(outside, access, "transactions", &query).await?;
        transactions.extend(page.items);
        let Some(next) = page.cursor.next else { break };
        pages.turn(transactions.len(), &next)?;
        cursor = Some(next);
    }
    let several = list.iter().any(|a| a.connection.name != list[0].connection.name);
    let trouble = list.iter().any(|a| a.status == "INACTIVE").then_some("access_expired");
    let mut delivery = Delivery { trouble, listed: Some(listed), ..Delivery::default() };
    for account in list {
        let entries: Vec<Entry> = transactions.extract_if(.., |t| t.account == account.id).map(entry).collect();
        let Some(balance) = account.balance else { continue };
        delivery.accounts.push(Delivered {
            reference: account.id,
            name: titled(&account.connection.name, &account.name, several),
            // Card numbers come with stars, and two cards can look the same.
            iban: account.formatted_account.filter(|n| !n.is_empty() && !n.contains('*')),
            kind: match account.kind.as_str() {
                "CHECKING" => Some("giro"),
                "SAVINGS" => Some("sparen"),
                "INVESTMENT" | "KIWISAVER" => Some("depot"),
                _ => None,
            },
            sort: match account.kind.as_str() {
                "CREDITCARD" => Some("kreditkarte"),
                "TERMDEPOSIT" => Some("festgeld"),
                _ => None,
            },
            currency: balance.currency,
            statement: Statement { balance: standing(&entries, in_cents(balance.current)), entries, ..Statement::default() },
            gaps: account.status == "INACTIVE",
            ..Delivered::default()
        });
    }
    Ok(delivery)
}

fn entry(t: Transaction) -> Entry {
    let notes = [t.meta.particulars, t.meta.code, t.meta.reference].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let (payee, purpose) = match t.merchant {
        Some(merchant) if notes.is_empty() => (merchant.name, t.description),
        Some(merchant) => (merchant.name, notes),
        None => (t.description, notes),
    };
    Entry { day: day_in(ZONE, t.date), payee, purpose, iban: t.meta.other_account, amount: in_cents(t.amount), reference: Some(t.id), ..Entry::default() }
}

async fn get<T: DeserializeOwned>(outside: &Outside, access: &Value, path: &str, query: &[(&str, String)]) -> Result<T> {
    let request = outside.get(&format!("{API}/{path}")).query(query);
    outside::json(request.bearer_auth(secret(access, "user")).header("X-Akahu-Id", secret(access, "app"))).await
}

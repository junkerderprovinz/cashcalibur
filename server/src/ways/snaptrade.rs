//! SnapTrade for brokers, mostly in North America, with a personal key.

use std::collections::BTreeMap;

use aws_lc_rs::hmac;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use reqwest::Url;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Delivered, Delivery, Holding, Pages, Past, Reach, secret, standing, titled};
use crate::calendar::days_between;
use crate::error::Result;
use crate::import::{day, decimal, in_cents};
use crate::intake::{Entry, Statement};
use crate::outside::{self, Outside};

const API: &str = "https://api.snaptrade.com";

/// How often to look whether the service has read all of a broker's history, and
/// for how many days.
const LOOK: SignedDuration = SignedDuration::from_hours(1);
const PATIENCE: i32 = 3;

/// What counts as income or cost in an account with shares. Buying and selling
/// only turns one part of it into another.
const COUNTED: [&str; 7] = ["DIVIDEND", "SUBSTITUTE_DIVIDEND", "CAPITAL_GAINS_LONG", "CAPITAL_GAINS_SHORT", "INTEREST", "FEE", "TAX"];

/// Their price is not that of one piece.
const DERIVED: [&str; 4] = ["option", "future", "future_option", "cfd"];

#[derive(Deserialize)]
struct Connection {
    id: String,
    #[serde(default)]
    disabled: bool,
    brokerage: Broker,
}

#[derive(Deserialize)]
struct Broker {
    name: String,
}

#[derive(Deserialize)]
struct Results<T> {
    results: Vec<T>,
}

#[derive(Deserialize)]
struct Account {
    id: String,
    kind: String,
    connection_id: String,
    status: Option<String>,
    display_name: Option<String>,
    masked_account_number: Option<String>,
    is_paper: Option<bool>,
    net_value: Option<Net>,
    #[serde(default)]
    sync_status: Status,
}

#[derive(Deserialize)]
struct Net {
    amount: Option<f64>,
    currency: Option<String>,
}

#[derive(Deserialize, Default)]
struct Status {
    transactions: Option<Reading>,
}

#[derive(Deserialize)]
struct Reading {
    /// Missing where the broker does not say.
    initial_sync_completed: Option<bool>,
}

#[derive(Deserialize)]
struct Balances {
    cash: Option<Vec<Cash>>,
}

#[derive(Deserialize)]
struct Cash {
    currency: String,
    amount: String,
}

#[derive(Deserialize)]
struct Position {
    instrument: Instrument,
    units: Option<String>,
    price: Option<String>,
    cost_basis: Option<String>,
    currency: Option<String>,
    cash_equivalent: Option<bool>,
}

#[derive(Deserialize)]
struct Instrument {
    kind: String,
    symbol: Option<String>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    data: Vec<Transaction>,
    pagination: Pagination,
}

#[derive(Deserialize)]
struct Pagination {
    total: usize,
}

#[derive(Deserialize)]
struct Transaction {
    transaction_id: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    date: String,
    description: Option<String>,
    priced_in: Option<Priced>,
    amount: String,
}

#[derive(Deserialize)]
struct Priced {
    code: Option<String>,
}

struct Service<'a> {
    outside: &'a Outside,
    client: &'a str,
    key: hmac::Key,
}

impl Service<'_> {
    /// The signature covers path and query exactly as they are sent.
    async fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Result<T> {
        let mut url = Url::parse(API)?;
        url.set_path(path);
        url.query_pairs_mut().append_pair("clientId", self.client).append_pair("timestamp", &Timestamp::now().as_second().to_string()).extend_pairs(query);
        let signed = format!(r#"{{"content":null,"path":"{}","query":"{}"}}"#, url.path(), url.query().unwrap_or_default());
        let signature = STANDARD.encode(hmac::sign(&self.key, signed.as_bytes()));
        outside::json(self.outside.get(url.as_str()).header("Signature", signature)).await
    }

    async fn transactions(&self, account: &str, since: Option<Date>) -> Result<Vec<Transaction>> {
        let mut list = vec![];
        let mut pages = Pages::default();
        loop {
            let mut query = vec![("offset", list.len().to_string()), ("limit", "1000".to_owned())];
            query.extend(since.map(|day| ("startDate", day.to_string())));
            let page: Page = self.get(&format!("/accounts/{account}/transactions"), &query).await?;
            let last = page.data.is_empty();
            list.extend(page.data);
            if last || list.len() >= page.pagination.total {
                return Ok(list);
            }
            pages.turn(list.len(), &list.len().to_string())?;
        }
    }
}

pub async fn fetch(outside: &Outside, access: &Value, reach: &Reach, today: Date) -> Result<Delivery> {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret(access, "key").as_bytes());
    let service = Service { outside, client: secret(access, "client"), key };
    let connections: Vec<Connection> = service.get("/authorizations", &[]).await?;
    let accounts: Results<Account> = service.get("/accounts/all", &[]).await?;
    let mut accounts = accounts.results;
    accounts.retain(|a| a.is_paper != Some(true) && !matches!(a.status.as_deref(), Some("closed" | "archived")));
    let reading = |a: &Account| a.sync_status.transactions.as_ref().is_some_and(|t| t.initial_sync_completed == Some(false));
    let unread = accounts.iter().any(reading);
    let first = access["reading"].as_str().and_then(day).unwrap_or(today);
    let wait = unread && days_between(first, today) < PATIENCE;
    let mut kept = access.clone();
    kept["reading"] = json!(unread.then_some(first));
    let mut delivery = Delivery {
        access: Some(kept),
        more: wait.then_some(LOOK),
        trouble: connections.iter().any(|c| c.disabled).then_some("access_expired"),
        listed: Some(accounts.iter().map(|a| a.id.clone()).collect()),
        ..Delivery::default()
    };
    for account in accounts {
        let past = reach.past(&account.id, None)?;
        let gaps = wait && reading(&account);
        let broker = connections.iter().find(|c| c.id == account.connection_id).map_or("SnapTrade", |c| c.brokerage.name.as_str());
        let name = account.display_name.clone().or(account.masked_account_number.clone()).unwrap_or_else(|| broker.to_owned());
        let name = titled(broker, &name, connections.len() > 1);
        let account = if account.kind == "investment" { invested(&service, account, name, past).await } else { plain(&service, account, name, past).await };
        delivery.add(account.map(|a| Delivered { gaps, ..a }))?;
    }
    delivery.checked()
}

async fn plain(service: &Service<'_>, account: Account, name: String, past: Past) -> Result<Delivered> {
    let entries: Vec<Entry> = service.transactions(&account.id, past.since).await?.into_iter().filter_map(entry).collect();
    let net = account.net_value;
    let balance = net.as_ref().and_then(|n| n.amount).and_then(|amount| standing(&entries, in_cents(amount)));
    let currency = net.and_then(|n| n.currency).or(past.currency).unwrap_or_else(|| "USD".into());
    Ok(Delivered { reference: account.id, name, currency, statement: Statement { entries, balance, ..Statement::default() }, ..Delivered::default() })
}

async fn invested(service: &Service<'_>, account: Account, name: String, past: Past) -> Result<Delivered> {
    let balances: Balances = service.get(&format!("/accounts/{}/balances/v2", account.id), &[]).await?;
    let positions: Results<Position> = service.get(&format!("/accounts/{}/positions/all", account.id), &[]).await?;
    let transactions = service.transactions(&account.id, past.since).await?;
    let known = balances.cash.is_some();
    let cash = balances.cash.unwrap_or_default();
    let currency = account.net_value.and_then(|n| n.currency).or(past.currency);
    let currency = currency.or(cash.first().map(|c| c.currency.clone())).unwrap_or_else(|| "USD".into());
    let mut entries: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
    for t in transactions.into_iter().filter(|t| COUNTED.contains(&t.kind.as_str())) {
        let priced = t.priced_in.as_ref().and_then(|p| p.code.clone()).unwrap_or_else(|| currency.clone());
        entries.entry(priced).or_default().extend(entry(t));
    }
    let mut new = Delivered { reference: account.id, name, kind: Some("depot"), currency, holdings: Some(vec![]), ..Delivered::default() };
    if known {
        // A currency without cash is not in the list.
        new.statement.balance = standing(&[], 0);
    }
    for (currency, entries) in entries {
        new.part(&currency).entries = entries;
    }
    for c in cash {
        let statement = new.part(&c.currency);
        statement.balance = decimal(&c.amount).and_then(|cents| standing(&statement.entries, cents));
    }
    for p in positions.results {
        // A money market fund is part of the cash already.
        if p.cash_equivalent == Some(true) || p.instrument.kind == "cash" || DERIVED.contains(&p.instrument.kind.as_str()) {
            continue;
        }
        let priced = p.currency.clone().unwrap_or_else(|| new.currency.clone());
        if let Some(holding) = holding(p) {
            new.lay(&priced).push(holding);
        }
    }
    Ok(new)
}

fn entry(t: Transaction) -> Option<Entry> {
    let payee = t.description.filter(|d| !d.is_empty()).unwrap_or(t.kind);
    Some(Entry { day: day(&t.date)?, payee, amount: decimal(&t.amount)?, reference: t.transaction_id, ..Entry::default() })
}

fn holding(p: Position) -> Option<Holding> {
    let sign = p.instrument.symbol?;
    let number = |text: Option<String>| text?.parse().ok();
    Some(Holding {
        name: p.instrument.description.unwrap_or_else(|| sign.clone()),
        isin: sign,
        pieces: number(p.units)?,
        price: number(p.price),
        paid: number(p.cost_basis),
    })
}

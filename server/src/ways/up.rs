//! Up, a bank in Australia.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Delivered, Delivery, Pages, Reach, secret, standing};
use crate::calendar::{days_later, start_of};
use crate::error::{Error, Result};
use crate::import::day;
use crate::intake::{Entry, Statement};
use crate::outside::{self, Outside};

const API: &str = "https://api.up.com.au/api/v1";

/// A purchase can be held for weeks, and the service finds it only by the day it
/// was made.
const HELD: i32 = 60;

#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    links: Links,
}

#[derive(Deserialize)]
struct Links {
    next: Option<String>,
}

#[derive(Deserialize)]
struct Account {
    id: String,
    attributes: About,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct About {
    display_name: String,
    account_type: String,
    balance: Money,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Money {
    currency_code: String,
    value_in_base_units: i64,
}

#[derive(Deserialize)]
struct Transaction {
    id: String,
    attributes: Details,
    relationships: Relations,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Details {
    description: String,
    message: Option<String>,
    amount: Money,
    /// Empty while the money is only held.
    settled_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Relations {
    transfer_account: Relation,
}

#[derive(Deserialize)]
struct Relation {
    data: Option<Other>,
}

#[derive(Deserialize)]
struct Other {
    id: String,
}

pub async fn fetch(outside: &Outside, access: &Value, reach: &Reach) -> Result<Delivery> {
    let token = secret(access, "token");
    let size = ("page[size]", "100".to_owned());
    let accounts: Vec<Account> = all(outside, token, "/accounts", std::slice::from_ref(&size)).await?;
    let mut delivery = Delivery { listed: Some(accounts.iter().map(|a| a.id.clone()).collect()), ..Delivery::default() };
    for Account { id, attributes: about } in accounts {
        let mut query = vec![size.clone()];
        query.extend(reach.since(&id, None)?.map(|day| ("filter[since]", start_of(days_later(day, -HELD)).to_string())));
        let list: Vec<Transaction> = all(outside, token, &format!("/accounts/{id}/transactions"), &query).await?;
        let held: i64 = list.iter().filter(|t| t.attributes.settled_at.is_none()).map(|t| t.attributes.amount.value_in_base_units).sum();
        let entries: Vec<Entry> = list.into_iter().filter_map(entry).collect();
        delivery.accounts.push(Delivered {
            name: about.display_name,
            kind: match about.account_type.as_str() {
                "TRANSACTIONAL" => Some("giro"),
                "SAVER" => Some("sparen"),
                _ => None,
            },
            currency: about.balance.currency_code,
            // Held money is off the balance before its booking is final.
            statement: Statement { balance: standing(&entries, about.balance.value_in_base_units - held), entries, ..Statement::default() },
            // The bank tells no account numbers, and a transfer names the other account by its id.
            iban: Some(id.clone()),
            reference: id,
            ..Delivered::default()
        });
    }
    Ok(delivery)
}

fn entry(t: Transaction) -> Option<Entry> {
    let about = t.attributes;
    Some(Entry {
        day: day(&about.settled_at?)?,
        payee: about.description,
        purpose: about.message.unwrap_or_default(),
        iban: t.relationships.transfer_account.data.map(|a| a.id),
        amount: about.amount.value_in_base_units,
        reference: Some(t.id),
        ..Entry::default()
    })
}

async fn all<T: DeserializeOwned>(outside: &Outside, token: &str, path: &str, query: &[(&str, String)]) -> Result<Vec<T>> {
    let mut page: Page<T> = outside::json(outside.get(&format!("{API}{path}")).query(query).bearer_auth(token)).await?;
    let mut list = page.data;
    let mut pages = Pages::default();
    while let Some(next) = page.links.next {
        pages.turn(list.len(), &next)?;
        // The token goes along to whatever address this is.
        if !next.starts_with(&format!("{API}/")) {
            return Err(Error::Upstream("service_unclear"));
        }
        page = outside::json(outside.get(&next).bearer_auth(token)).await?;
        list.extend(page.data);
    }
    Ok(list)
}

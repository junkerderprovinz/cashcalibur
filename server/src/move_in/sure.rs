//! The archive of Sure, which was Maybe before. Its CSV files do not say which
//! bookings are transfers, the lines of JSON beside them do.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};

use jiff::civil::Date;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use zip::ZipArchive;

use super::apps::{Found, Label, MOST_ROWS, Opening, Row, first_named, label, numbered, payable, stated};
use super::json::{self, Cell};
use super::sheet;
use crate::error::{Error, Result};
use crate::import::{day, decimal};
use crate::intake::Entry;

/// Accounts whose balance is what somebody owes.
const DEBTS: [&str; 3] = ["CreditCard", "Loan", "OtherLiability"];

/// Accounts that hold shares beside their money.
const DEPOTS: [&str; 2] = ["Investment", "Crypto"];

/// Accounts that are of use without any bookings.
const PLAIN: [&str; 2] = ["Depository", "CreditCard"];

const MOVES: [&str; 4] = ["funds_movement", "cc_payment", "loan_payment", "investment_contribution"];

pub fn read(bytes: &[u8], today: Date) -> Result<Found> {
    let lines = unpacked(bytes)?;
    json::must_fit(lines.as_bytes())?;
    let family = Family::of(&lines).map_err(|_| Error::Invalid("file_unknown"))?;
    if family.accounts.is_empty() {
        return Err(Error::Invalid("file_unknown"));
    }
    if family.bookings.len() > MOST_ROWS { Err(Error::Invalid("file_too_large")) } else { family.found(today) }
}

fn unpacked(bytes: &[u8]) -> Result<String> {
    let unknown = || Error::Invalid("file_unknown");
    sheet::must_fit(bytes)?;
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| unknown())?;
    let mut text = String::new();
    zip.by_name("all.ndjson").map_err(|_| unknown())?.read_to_string(&mut text).map_err(|_| unknown())?;
    Ok(text)
}

#[derive(Deserialize)]
struct Kind {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct Of<T> {
    data: T,
}

fn data<T: DeserializeOwned>(line: &str) -> serde_json::Result<T> {
    serde_json::from_str::<Of<T>>(line).map(|of| of.data)
}

#[derive(Deserialize)]
struct Account {
    id: String,
    name: String,
    balance: Cell,
    #[serde(default)]
    cash_balance: Cell,
    currency: String,
    #[serde(default)]
    accountable_type: Cell,
    #[serde(default)]
    status: Cell,
}

#[derive(Deserialize)]
struct Category {
    id: String,
    name: String,
    parent_id: Option<String>,
}

#[derive(Deserialize)]
struct Merchant {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Trade {
    account_id: String,
}

#[derive(Deserialize)]
struct Transfer {
    inflow_transaction_id: String,
    outflow_transaction_id: String,
}

/// A booking or a part of one, which goes by the day and account of the whole.
#[derive(Deserialize)]
struct Booking {
    id: String,
    #[serde(default)]
    account_id: String,
    #[serde(default)]
    date: String,
    amount: Cell,
    currency: String,
    #[serde(default)]
    name: Cell,
    #[serde(default)]
    notes: Cell,
    category_id: Option<String>,
    merchant_id: Option<String>,
    #[serde(default)]
    kind: Cell,
    #[serde(default)]
    exchange_rate: Cell,
    #[serde(default)]
    split_lines: Vec<Booking>,
}

#[derive(Default)]
struct Family {
    accounts: Vec<Account>,
    categories: HashMap<String, Category>,
    merchants: HashMap<String, String>,
    bookings: Vec<Booking>,
    /// Which booking is on the other side of a transfer.
    pairs: HashMap<String, String>,
    trades: Vec<Trade>,
}

impl Family {
    fn of(lines: &str) -> serde_json::Result<Family> {
        let mut family = Family::default();
        for line in lines.lines().filter(|line| !line.trim().is_empty()) {
            match serde_json::from_str::<Kind>(line)?.kind.as_str() {
                "Account" => family.accounts.push(data(line)?),
                "Category" => {
                    let category: Category = data(line)?;
                    family.categories.insert(category.id.clone(), category);
                }
                "Merchant" | "ProviderMerchant" => {
                    let merchant: Merchant = data(line)?;
                    family.merchants.insert(merchant.id, merchant.name);
                }
                "Transaction" => family.bookings.push(data(line)?),
                "Transfer" => {
                    let transfer: Transfer = data(line)?;
                    family.pairs.insert(transfer.inflow_transaction_id.clone(), transfer.outflow_transaction_id.clone());
                    family.pairs.insert(transfer.outflow_transaction_id, transfer.inflow_transaction_id);
                }
                "Trade" => family.trades.push(data(line)?),
                _ => {}
            }
        }
        Ok(family)
    }

    fn label(&self, category: Option<&String>) -> Option<Label> {
        let category = self.categories.get(category?)?;
        let group = category.parent_id.as_ref().and_then(|id| self.categories.get(id));
        label(group.map_or("", |g| &g.name), &category.name)
    }

    fn found(&self, today: Date) -> Result<Found> {
        let mut found = Found::default();
        let mut taken = HashMap::new();
        let mut accounts: HashMap<&str, (&Account, String)> = HashMap::new();
        for account in self.accounts.iter().filter(|a| a.status.0 != "pending_deletion") {
            let name = numbered(&mut taken, &account.name);
            if account.status.0 == "disabled" {
                found.closed.insert(name.clone());
            }
            accounts.insert(&account.id, (account, name));
        }
        found.trades = self.trades.iter().filter(|t| accounts.contains_key(t.account_id.as_str())).count();

        let mut account_of: HashMap<&str, &str> = HashMap::new();
        for booking in &self.bookings {
            for part in std::iter::once(booking).chain(&booking.split_lines) {
                account_of.insert(&part.id, &booking.account_id);
            }
        }
        let other_side = |id: &str| accounts.get(account_of.get(self.pairs.get(id)?.as_str())?).map(|(_, name)| name.clone());

        for whole in &self.bookings {
            let Some((account, name)) = accounts.get(whole.account_id.as_str()) else { continue };
            let mut left = came_in(whole, account)?;
            let mut parts = vec![];
            for part in &whole.split_lines {
                let amount = came_in(part, account)?;
                left -= amount;
                parts.push((part, amount));
            }
            parts.push((whole, left));
            let Some(day) = day(&whole.date) else {
                found.undated += parts.iter().filter(|(_, amount)| *amount != 0).count();
                continue;
            };
            for (part, amount) in parts {
                let other = other_side(&part.id).filter(|other| other != name);
                let merchant = part.merchant_id.as_ref().or(whole.merchant_id.as_ref()).and_then(|id| self.merchants.get(id));
                let payee = first_named([other.as_deref().unwrap_or_default(), merchant.map_or("", String::as_str), &part.name.0, &whole.name.0]);
                found.rows.push(Row {
                    account: name.clone(),
                    currency: Some(account.currency.clone()),
                    entry: Entry {
                        day,
                        payee: payee.to_owned(),
                        purpose: Some(&part.name.0).filter(|n| *n != payee).cloned().unwrap_or_default(),
                        amount,
                        reference: Some(part.id.clone()),
                        ..Entry::default()
                    },
                    label: self.label(part.category_id.as_ref()),
                    note: Some(part.notes.0.clone()).filter(|n| !n.is_empty()),
                    moved: other.is_some() || MOVES.contains(&part.kind.0.as_str()),
                    other,
                    ..Row::default()
                });
            }
        }

        let day = stated(&found.rows, today);
        let used: HashSet<String> = found.rows.iter().map(|r| r.account.clone()).collect();
        for (account, name) in accounts.into_values() {
            let kind = account.accountable_type.0.as_str();
            let held = if DEPOTS.contains(&kind) && !account.cash_balance.0.is_empty() { &account.cash_balance } else { &account.balance };
            let held = in_file(held)?;
            let amount = if DEBTS.contains(&kind) { -held } else { held };
            if used.contains(&name) {
                found.balances.insert(name, (day, amount));
            } else if PLAIN.contains(&kind) {
                found.openings.insert(name, Opening { amount, currency: Some(account.currency.clone()), ..Opening::default() });
            }
        }
        Ok(found)
    }
}

fn in_file(amount: &Cell) -> Result<i64> {
    payable(decimal(&amount.0).ok_or(Error::Invalid("file_unknown"))?)
}

/// What a booking brought the account. Sure counts what goes out as positive.
fn came_in(booking: &Booking, account: &Account) -> Result<i64> {
    let amount = -in_file(&booking.amount)?;
    if booking.currency == account.currency {
        return Ok(amount);
    }
    let rate = booking.exchange_rate.0.parse().ok().filter(|rate: &f64| rate.is_finite() && *rate > 0.0);
    payable((amount as f64 * rate.ok_or(Error::Invalid("currency_mixed"))?).round() as i64)
}

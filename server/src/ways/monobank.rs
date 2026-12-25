//! Monobank, a bank in Ukraine. It hands out one statement of a month per
//! minute, so the access also remembers what is still to be asked for.

use std::collections::VecDeque;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Delivered, Delivery, Reach, day_in};
use crate::calendar::start_of;
use crate::error::{Error, Result};
use crate::intake::{Entry, Statement};
use crate::outside::{self, Outside};

const API: &str = "https://api.monobank.ua";
const ZONE: &str = "Europe/Kyiv";
const DAY: i64 = 24 * 60 * 60;
const YEAR: i64 = 365 * DAY;
/// The longest time one statement may cover.
const MONTH: i64 = 31 * DAY;
/// A purchase can be held for weeks, and a statement shows it on the day it was
/// made. A day less than a month, so that one statement does.
const HELD: i64 = 30 * DAY;
/// The service answers once a minute.
const PAUSE: SignedDuration = SignedDuration::from_secs(61);
/// As many bookings as one statement holds.
const FULL: usize = 500;

#[derive(Serialize, Deserialize)]
struct Access {
    token: String,
    #[serde(default)]
    accounts: Vec<Known>,
    #[serde(default)]
    left: VecDeque<Window>,
}

/// An account as it stood when this round began.
#[derive(Serialize, Deserialize)]
struct Known {
    id: String,
    name: String,
    currency: String,
    iban: Option<String>,
    jar: bool,
    at: i64,
    balance: i64,
}

#[derive(Serialize, Deserialize)]
struct Window {
    account: String,
    from: i64,
    to: i64,
}

#[derive(Deserialize)]
struct Info {
    accounts: Vec<Account>,
    #[serde(default)]
    jars: Vec<Jar>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    id: String,
    balance: i64,
    credit_limit: i64,
    #[serde(rename = "type")]
    kind: String,
    currency_code: u16,
    #[serde(default)]
    masked_pan: Vec<String>,
    iban: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Jar {
    id: String,
    title: String,
    currency_code: u16,
    balance: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    time: i64,
    description: String,
    hold: bool,
    amount: i64,
    comment: Option<String>,
    counter_iban: Option<String>,
    counter_name: Option<String>,
}

pub async fn fetch(outside: &Outside, access: &Value, reach: &Reach) -> Result<Delivery> {
    let mut access: Access = serde_json::from_value(access.clone())?;
    let mut delivery = Delivery::default();
    if access.left.is_empty() {
        let info: Info = match outside::json(outside.get(&format!("{API}/personal/client-info")).header("X-Token", &access.token)).await {
            // It was asked less than a minute ago.
            Err(Error::Upstream("service_busy")) if reach.bank.is_some() => return Ok(delivery),
            other => other?,
        };
        let now = Timestamp::now().as_second();
        access.accounts = known(info, now, &mut delivery.trouble);
        let mut from = vec![];
        for account in &access.accounts {
            let since = reach.since(&account.id, account.iban.as_deref())?;
            from.push((account, since.map_or(now - YEAR, |day| start_of(day).as_second().min(now - HELD))));
        }
        access.left = windows(&from, now);
        delivery.accounts = access.accounts.iter().map(|a| delivered(a, vec![])).collect();
        delivery.listed = delivery.trouble.is_none().then(|| access.accounts.iter().map(|a| a.id.clone()).collect());
    }
    if let Some(window) = access.left.pop_front() {
        let url = format!("{API}/personal/statement/{}/{}/{}", window.account, window.from, window.to);
        match outside::json::<Vec<Item>>(outside.get(&url).header("X-Token", &access.token)).await {
            Ok(items) => {
                let oldest = items.iter().map(|i| i.time).min();
                if let Some(to) = oldest.filter(|_| items.len() == FULL) {
                    access.left.push_front(Window { to, account: window.account.clone(), from: window.from });
                }
                if let Some(account) = access.accounts.iter_mut().find(|a| a.id == window.account) {
                    // Held money is off the balance before its booking is final.
                    if window.to == account.at {
                        account.balance -= items.iter().filter(|i| i.hold).map(|i| i.amount).sum::<i64>();
                    }
                    let new = delivered(account, items.into_iter().filter(|i| !i.hold).filter_map(entry).collect());
                    match delivery.accounts.iter_mut().find(|a| a.reference == new.reference) {
                        Some(first) => *first = new,
                        None => delivery.accounts.push(new),
                    }
                }
            }
            Err(Error::Upstream("service_busy")) => access.left.push_front(window),
            Err(e) => return Err(e),
        }
    }
    if access.left.is_empty() {
        let rest: Vec<&Known> = access.accounts.iter().filter(|a| delivery.accounts.iter().all(|new| new.reference != a.id)).collect();
        delivery.accounts.extend(rest.into_iter().map(|a| delivered(a, vec![])));
    } else {
        delivery.more = Some(PAUSE);
        // The round only counts once all of it is here.
        delivery.accounts.iter_mut().for_each(|a| a.gaps = true);
    }
    delivery.access = Some(serde_json::to_value(access)?);
    Ok(delivery)
}

fn known(info: Info, at: i64, trouble: &mut Option<&'static str>) -> Vec<Known> {
    let accounts = info.accounts.into_iter().map(|a| {
        let card = a.masked_pan.first().and_then(|pan| pan.get(pan.len().checked_sub(4)?..)).unwrap_or_default();
        let name = format!("{} {card}", a.kind).trim_end().to_owned();
        (a.currency_code, Known { id: a.id, name, currency: String::new(), iban: a.iban, jar: false, at, balance: a.balance - a.credit_limit })
    });
    let jars = info
        .jars
        .into_iter()
        .map(|j| (j.currency_code, Known { id: j.id, name: j.title, currency: String::new(), iban: None, jar: true, at, balance: j.balance }));
    let mut list = vec![];
    for (number, account) in accounts.chain(jars) {
        match currency(number) {
            Some(currency) => list.push(Known { currency: currency.to_owned(), ..account }),
            None => *trouble = Some("currency_unknown"),
        }
    }
    list
}

/// The newest month of every account goes first.
fn windows(accounts: &[(&Known, i64)], mut to: i64) -> VecDeque<Window> {
    let mut list = VecDeque::new();
    while accounts.iter().any(|(_, from)| to > *from) {
        let start = to - MONTH;
        list.extend(accounts.iter().filter(|(_, from)| to > *from).map(|(a, from)| Window { account: a.id.clone(), from: start.max(*from), to }));
        to = start;
    }
    list
}

fn delivered(account: &Known, entries: Vec<Entry>) -> Delivered {
    Delivered {
        reference: account.id.clone(),
        name: account.name.clone(),
        iban: account.iban.clone(),
        kind: Some(if account.jar { "sparen" } else { "giro" }),
        currency: account.currency.clone(),
        statement: Statement { entries, balance: day(account.at).map(|day| (day, account.balance)), ..Statement::default() },
        ..Delivered::default()
    }
}

fn entry(i: Item) -> Option<Entry> {
    let (payee, about) = match i.counter_name.filter(|n| !n.is_empty()) {
        Some(name) => (name, i.description),
        None => (i.description, String::new()),
    };
    Some(Entry {
        day: day(i.time)?,
        payee,
        purpose: i.comment.unwrap_or(about),
        iban: i.counter_iban,
        amount: i.amount,
        reference: Some(i.id),
        ..Entry::default()
    })
}

fn day(seconds: i64) -> Option<Date> {
    Some(day_in(ZONE, Timestamp::from_second(seconds).ok()?))
}

/// The letters for a currency number of ISO 4217.
fn currency(number: u16) -> Option<&'static str> {
    Some(match number {
        980 => "UAH",
        840 => "USD",
        978 => "EUR",
        985 => "PLN",
        826 => "GBP",
        756 => "CHF",
        203 => "CZK",
        _ => return None,
    })
}

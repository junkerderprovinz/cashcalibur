//! SimpleFIN Bridge for banks in the USA and Canada.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use reqwest::{Method, Url};
use serde::Deserialize;
use serde_json::Value;

use super::{ACCOUNTS, Delivered, Delivery, Fields, NAME, Reach, cut, typed};
use crate::app::App;
use crate::auth::digest;
use crate::calendar::{day_of, days_later, start_of};
use crate::error::{Error, Result};
use crate::import::decimal;
use crate::intake::{Entry, Statement};
use crate::outside::{self, Outside};

/// The longest time the service answers for at once.
const WINDOW: i32 = 89;

/// How many of them to ask for in one fetch. The service takes no more than 24
/// questions a day, and there are four fetches.
const WINDOWS: usize = 6;

/// The most one answer may hold, since anybody can have a server that gives
/// them. The other limit is for the access itself.
const LARGEST: usize = 16 << 20;
const LONGEST: usize = 8 << 10;

/// How long an access waits to be written down.
const LIFE: SignedDuration = SignedDuration::from_hours(1);

#[derive(Deserialize)]
struct Set {
    #[serde(default, rename = "errlist")]
    complaints: Vec<Complaint>,
    #[serde(default)]
    connections: Vec<Connection>,
    accounts: Vec<Account>,
}

impl Set {
    fn concerned(&self, account: &Account) -> bool {
        self.complaints.iter().any(|c| c.trouble().is_some() && c.concerns(account))
    }
}

/// What is wrong with an account, with a bank, or with everything if it names
/// neither.
#[derive(Deserialize)]
struct Complaint {
    code: String,
    conn_id: Option<String>,
    account_id: Option<String>,
}

impl Complaint {
    /// What the user can do about it. The rest of the general ones is about the
    /// question and not about a bank.
    fn trouble(&self) -> Option<&'static str> {
        match self.code.as_str() {
            "con.auth" | "gen.auth" => Some("access_expired"),
            code if code.starts_with("con.") || code.starts_with("act.") => Some("service_down"),
            _ => None,
        }
    }

    fn concerns(&self, account: &Account) -> bool {
        match (&self.account_id, &self.conn_id) {
            (Some(id), _) => *id == account.id,
            (None, bank) => bank.is_none() || *bank == account.connection,
        }
    }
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

/// The access of the last setup token of each person. The service hands it out
/// only once, so a first fetch that fails must not lose it.
#[derive(Default)]
pub struct Claimed(Mutex<HashMap<i64, Claim>>);

struct Claim {
    token: Vec<u8>,
    access: Value,
    at: Timestamp,
}

impl Claimed {
    fn claims(&self) -> MutexGuard<'_, HashMap<i64, Claim>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn forget(&self, person: i64) {
        self.claims().remove(&person);
    }
}

/// A setup token is the address, in base64, that hands out the real access
/// once.
pub async fn open(app: &App, person: i64, fields: &Fields) -> Result<Value> {
    let typed = typed(fields, "token")?;
    let token = digest(typed);
    if let Some(claim) = app.claimed.claims().get(&person).filter(|c| c.token == token && Timestamp::now().duration_since(c.at) < LIFE) {
        return Ok(claim.access.clone());
    }
    let wrong = || Error::Invalid("token_wrong");
    let claim = decode(typed).ok_or_else(wrong)?;
    let claim = app.outside.typed(Method::POST, &claim).map_err(|_| wrong())?;
    let access = outside::bytes(outside::send(claim.header("content-length", "0")).await?, LONGEST).await?;
    let access = Value::String(String::from_utf8_lossy(&access).trim().to_owned());
    app.claimed.claims().insert(person, Claim { token, access: access.clone(), at: Timestamp::now() });
    Ok(access)
}

fn decode(token: &str) -> Option<String> {
    use base64::Engine;
    String::from_utf8(base64::engine::general_purpose::STANDARD.decode(token).ok()?).ok()
}

struct Bridge<'a> {
    outside: &'a Outside,
    address: String,
    user: String,
    password: Option<String>,
}

impl Bridge<'_> {
    async fn ask(&self, from: Date, to: Option<Date>) -> Result<Set> {
        let seconds = |day: Date| start_of(day).as_second().to_string();
        let mut query = vec![("version", "2".to_owned()), ("start-date", seconds(from))];
        query.extend(to.map(|day| ("end-date", seconds(day))));
        let request = self.outside.typed(Method::GET, &self.address).map_err(|_| Error::Upstream("access_refused"))?;
        let answer = outside::send(request.query(&query).basic_auth(&self.user, self.password.as_ref())).await?;
        let set: Set = outside::read_within(answer, LARGEST).await?;
        let few = [set.accounts.len(), set.connections.len(), set.complaints.len()].into_iter().all(|n| n <= ACCOUNTS);
        if few { Ok(set) } else { Err(Error::Upstream("service_unclear")) }
    }
}

pub async fn fetch(outside: &Outside, access: &Value, reach: &Reach) -> Result<Delivery> {
    let mut url = Url::parse(access.as_str().unwrap_or_default()).map_err(|_| Error::Upstream("access_refused"))?;
    let (user, password) = (url.username().to_owned(), url.password().map(str::to_owned));
    // The credentials go into a header instead of an address that may be logged.
    let _ = (url.set_username(""), url.set_password(None));
    let bridge = Bridge { outside, address: format!("{}/accounts", url.as_str().trim_end_matches('/')), user, password };

    let edge = days_later(day_of(Timestamp::now()), -WINDOW);
    let mut from = reach.oldest()?.map_or(edge, |day| day.max(edge));
    let mut set = bridge.ask(from, None).await?;
    // An older time only helps an account that can be read.
    let healthy: Vec<&str> = set.accounts.iter().filter(|a| !set.concerned(a)).map(|a| a.id.as_str()).collect();
    let start = if healthy.is_empty() { Some(from) } else { reach.earliest(healthy)? };
    let mut failed = None;
    for _ in 1..WINDOWS {
        if start.is_some_and(|start| start >= from) {
            break;
        }
        let to = from;
        from = days_later(to, -WINDOW).max(start.unwrap_or(Date::MIN));
        let older = match bridge.ask(from, Some(to)).await {
            Err(Error::Upstream(code)) => {
                failed = Some(code);
                break;
            }
            other => other?,
        };
        set.complaints.extend(older.complaints);
        let mut fresh = false;
        for account in older.accounts {
            let Some(known) = set.accounts.iter_mut().find(|a| a.id == account.id) else { continue };
            fresh |= extend(&mut known.transactions, account.transactions);
        }
        // Without a day to go back to, the history ends where nothing is left.
        if start.is_none() && !fresh {
            break;
        }
    }

    // A line of the log is too good for whatever else comes instead of a code.
    let is_code = |code: &str| code.len() <= 40 && code.bytes().all(|b| b.is_ascii_lowercase() || b"._-".contains(&b));
    for complaint in set.complaints.iter().filter(|c| is_code(&c.code)).take(10) {
        tracing::warn!("SimpleFIN complains: {}", complaint.code);
    }
    let codes: Vec<&str> = set.complaints.iter().filter_map(Complaint::trouble).collect();
    let trouble = codes.iter().find(|code| **code == "access_expired").or(codes.first()).copied().or(failed);
    let gaps: Vec<bool> = set.accounts.iter().map(|a| failed.is_some() || set.concerned(a)).collect();
    let listed = trouble.is_none().then(|| set.accounts.iter().map(|a| a.id.clone()).collect());
    let accounts = set.accounts.into_iter().zip(gaps).map(|(a, gaps)| Delivered { gaps, ..delivered(a, &set.connections) }).collect();
    Delivery { accounts, trouble, listed, ..Delivery::default() }.checked()
}

/// Returns whether anything was not there yet.
fn extend(known: &mut Vec<Transaction>, older: Vec<Transaction>) -> bool {
    let ids: HashSet<&str> = known.iter().map(|t| t.id.as_str()).collect();
    let new: Vec<_> = older.into_iter().filter(|t| !ids.contains(t.id.as_str())).collect();
    let fresh = !new.is_empty();
    known.extend(new);
    fresh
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
        name: bank.map_or(account.name.clone(), |b| format!("{} {}", cut(&b.name, NAME), account.name)),
        currency: account.currency,
        statement: Statement { entries, balance, ..Statement::default() },
        ..Delivered::default()
    }
}

fn day(seconds: i64) -> Option<Date> {
    Timestamp::from_second(seconds).ok().map(day_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_older_transactions_are_joined_in_no_time() {
        let list = |ids: std::ops::Range<usize>| -> Vec<Transaction> {
            ids.map(|n| Transaction { id: format!("transaction {n:06}"), posted: 1, amount: String::new(), description: String::new(), pending: false })
                .collect()
        };
        let mut known = list(0..40_000);
        let start = std::time::Instant::now();
        assert!(extend(&mut known, list(39_000..80_000)));
        assert!(!extend(&mut known, list(0..80_000)));
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        assert_eq!(known.len(), 80_000);
    }
}

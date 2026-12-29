//! Enable Banking for banks in Europe, through an application the user has
//! registered there for their own accounts.

mod consent;
mod service;

pub use consent::{back, banks, confirm, forget, look, set_up, start, waiting};

use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Delivered, Delivery, NAME, Pages, Reach, cut, standing};
use crate::app::App;
use crate::calendar::{day_of, days_between};
use crate::error::{Error, Result};
use crate::import::{decimal, safe_reference};
use crate::intake::{Entry, Statement};
use service::Service;

/// Banks show at least this many days without asking the user again.
const RECENT: i32 = 80;

/// What a bank hands over about one of its accounts means the same money. The
/// first in this list is the closest to what has been booked.
const BALANCES: [&str; 5] = ["ITBD", "CLBD", "XPCD", "ITAV", "CLAV"];

/// The currency of an account that has several.
const SEVERAL: &str = "XXX";

/// What is kept of a consent.
#[derive(Serialize, Deserialize)]
struct Access {
    bank: Bank,
    business: bool,
    accounts: Vec<Account>,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Bank {
    name: String,
    country: String,
}

#[derive(Serialize, Deserialize)]
struct Account {
    /// Changes with every consent, while the hash stays.
    uid: Option<String>,
    identification_hash: String,
    account_id: Option<Numbers>,
    details: Option<String>,
    product: Option<String>,
    cash_account_type: Option<String>,
    currency: String,
}

#[derive(Serialize, Deserialize)]
struct Numbers {
    iban: Option<String>,
}

#[derive(Deserialize)]
struct Balances {
    balances: Vec<Balance>,
}

#[derive(Deserialize)]
struct Balance {
    balance_amount: Money,
    balance_type: String,
    reference_date: Option<Date>,
}

#[derive(Deserialize)]
struct Money {
    currency: String,
    amount: String,
}

#[derive(Deserialize)]
struct Page {
    transactions: Vec<Transaction>,
    continuation_key: Option<String>,
}

#[derive(Deserialize)]
struct Transaction {
    entry_reference: Option<String>,
    transaction_amount: Money,
    credit_debit_indicator: String,
    status: String,
    booking_date: Option<Date>,
    value_date: Option<Date>,
    transaction_date: Option<Date>,
    creditor: Option<Party>,
    creditor_account: Option<Numbers>,
    debtor: Option<Party>,
    debtor_account: Option<Numbers>,
    remittance_information: Option<Vec<String>>,
    bank_transaction_code: Option<Code>,
}

#[derive(Deserialize)]
struct Party {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Code {
    description: Option<String>,
}

impl Account {
    /// Accounts in several currencies can share one number and with it the hash.
    fn reference(&self) -> String {
        format!("{} {}", self.identification_hash, self.currency)
    }

    fn iban(&self) -> Option<&str> {
        self.account_id.as_ref()?.iban.as_deref()
    }

    fn name(&self, bank: &str) -> String {
        let named = [&self.details, &self.product].into_iter().flatten().find(|n| !n.trim().is_empty());
        named.cloned().unwrap_or_else(|| {
            let iban = self.iban().unwrap_or_default();
            format!("{bank} {}", iban.get(iban.len().saturating_sub(4)..).unwrap_or_default())
        })
    }
}

pub async fn fetch(app: &App, access: &Value, reach: &Reach) -> Result<Delivery> {
    let access: Access = serde_json::from_value(access.clone())?;
    let service = Service::of(app)?;
    // The service leaves out the id of an account that is not part of the consent
    // any more.
    let open: Vec<(&String, &Account)> = access.accounts.iter().filter_map(|a| Some((a.uid.as_ref()?, a))).collect();
    if open.is_empty() {
        return Err(Error::Upstream("no_accounts"));
    }
    let mut delivery = Delivery { listed: Some(open.iter().map(|(_, a)| a.reference()).collect()), ..Delivery::default() };
    let mut numbers: Vec<&str> = vec![];
    for (uid, account) in open {
        // Only one of the accounts behind a number can be found by it.
        let iban = account.iban().filter(|iban| !numbers.contains(iban));
        numbers.extend(iban);
        let since = reach.since(&account.reference(), iban)?;
        match delivered(&service, uid, account, cut(&access.bank.name, NAME), since).await {
            Ok(Some(new)) => delivery.accounts.push(Delivered { iban: iban.map(str::to_owned), ..new }),
            Ok(None) => {}
            Err(Error::Upstream(code)) => delivery.trouble = Some(code),
            Err(e) => return Err(e),
        }
    }
    delivery.checked()
}

async fn delivered(service: &Service<'_>, uid: &str, account: &Account, bank: &str, since: Option<Date>) -> Result<Option<Delivered>> {
    let mut balances = service.get::<Balances>(&format!("/accounts/{uid}/balances"), &[]).await?.balances;
    balances.sort_by_key(|b| BALANCES.iter().position(|kind| *kind == b.balance_type).unwrap_or(BALANCES.len()));
    let several = account.currency == SEVERAL;
    // The banks list the currencies in any order.
    let first = || balances.iter().find(|b| b.balance_amount.currency == "EUR").or(balances.first());
    let currency = if several { first().map(|b| b.balance_amount.currency.clone()) } else { Some(account.currency.clone()) };
    let Some(currency) = currency else { return Ok(None) };
    let mut new = Delivered {
        reference: account.reference(),
        name: account.name(bank),
        kind: match account.cash_account_type.as_deref() {
            Some("CACC") => Some("giro"),
            Some("SVGS") => Some("sparen"),
            _ => None,
        },
        sort: (account.cash_account_type.as_deref() == Some("CARD")).then_some("kreditkarte"),
        currency,
        ..Delivered::default()
    };
    for t in transactions(service, uid, since).await? {
        let currency = t.transaction_amount.currency.clone();
        new.part(&currency).entries.extend(entry(t, bank));
    }
    for b in balances.into_iter().filter(|b| several || b.balance_amount.currency == account.currency) {
        let part: &mut Statement = new.part(&b.balance_amount.currency);
        if part.balance.is_none() {
            let cents = decimal(&b.balance_amount.amount);
            part.balance = cents.and_then(|cents| b.reference_date.map(|day| (day, cents)).or_else(|| standing(&part.entries, cents)));
        }
    }
    Ok(Some(new))
}

async fn transactions(service: &Service<'_>, uid: &str, since: Option<Date>) -> Result<Vec<Transaction>> {
    let today = day_of(Timestamp::now());
    let recent = since.filter(|day| days_between(*day, today) < RECENT);
    let mut query = match recent {
        Some(day) => vec![("date_from", day.to_string())],
        None => vec![("strategy", "longest".to_owned())],
    };
    let first = query.len();
    let mut list = vec![];
    let mut pages = Pages::default();
    loop {
        let page: Page = service.get(&format!("/accounts/{uid}/transactions"), &query).await?;
        list.extend(page.transactions);
        let Some(key) = page.continuation_key else { return Ok(list) };
        pages.turn(list.len(), &key)?;
        query.truncate(first);
        query.push(("continuation_key", key));
    }
}

fn entry(t: Transaction, bank: &str) -> Option<Entry> {
    let booked = t.status == "BOOK" || t.status == "OTHR" && t.booking_date.is_some();
    let day = t.booking_date.or(t.value_date).or(t.transaction_date).filter(|_| booked)?;
    let amount = decimal(&t.transaction_amount.amount)?.abs();
    let (amount, other, account) =
        if t.credit_debit_indicator == "DBIT" { (-amount, t.creditor, t.creditor_account) } else { (amount, t.debtor, t.debtor_account) };
    let said = |text: &String| !text.trim().is_empty();
    let mut lines = t.remittance_information.unwrap_or_default();
    lines.retain(said);
    let name = other.and_then(|o| o.name).filter(said);
    let nameless = name.is_none();
    let payee = name.or_else(|| (!lines.is_empty()).then(|| lines.remove(0)));
    let payee = payee.or(t.bank_transaction_code.and_then(|c| c.description).filter(said)).unwrap_or_else(|| bank.to_owned());
    Some(Entry {
        day,
        payee,
        purpose: lines.join(" "),
        iban: account.and_then(|a| a.iban),
        amount,
        reference: t.entry_reference.map(|r| safe_reference(&r, day, amount)),
        nameless,
        ..Entry::default()
    })
}

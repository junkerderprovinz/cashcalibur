//! German banks over FinTS 3.0 with PIN and TAN. Nothing is ever ordered, only
//! read.

mod banks;
mod media;
mod sign_in;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use fints_client::error::{FinTSError, TransportKind};
use fints_client::jobs::{self, AccountInfo, BankClient, Completed, Credentials, Dialog, Format, JobKind, JobValue, Range, Step};
use fints_client::return_code::{self, Category, Kind};
use fints_client::transport::{BoxFuture, Transport};
use fints_client::types::{AccountClass, Pin, ProductId, SecurityHolding, Transaction, UserId};
use fints_client::{BankConfig, SessionState};
use jiff::civil::Date;
use jiff::{ToSpan, ZonedDateTime};
use reqwest::header::CONTENT_TYPE;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Delivered, Delivery, Holding, POSITIONS, Reach, in_time};
use crate::app::App;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::import::cents;
use crate::intake::{Entry, Statement};
use crate::{outside, settings};
pub use sign_in::{Desk, about, answer, product, start, stop};
use sign_in::{LIFE, User};

/// The registration number every FinTS client has to name.
const PRODUCT: &str = "fintsProduct";

/// How often in a row a bank may refuse without a reason before the app waits for
/// the user. It may hide a wrong PIN behind that, and three of those lock a login.
pub const TRIES: i64 = 2;

/// How far back every bank answers.
const SHORT: i32 = 89;

/// What is kept to come back with.
#[derive(Clone, Serialize, Deserialize)]
struct Access {
    code: String,
    name: String,
    bic: String,
    address: String,
    login: String,
    pin: String,
    /// What the bank said about itself and the number it knows this server by,
    /// in the form the library writes.
    state: Option<String>,
}

impl Access {
    fn client(&self, app: &App) -> Result<BankClient> {
        let product = registration(&app.db())?.ok_or(Error::Invalid("product_missing"))?;
        let config = BankConfig::new(&self.name, &self.code, &self.bic, &self.address).with_profile(fints_client::banks::profile_by_blz(&self.code));
        let now = app.today().to_datetime(ZonedDateTime::now().time());
        Ok(BankClient::new(config, ProductId::new(product)).with_transport(Arc::new(Line::new(app))).with_now(now))
    }

    fn credentials(&self) -> Credentials {
        Credentials::new(UserId::new(&self.login), Pin::new(&self.pin))
    }
}

fn registration(db: &Connection) -> Result<Option<String>> {
    match std::env::var("FINTS_PRODUCT") {
        Ok(product) if !product.trim().is_empty() => Ok(Some(product.trim().to_owned())),
        _ => Ok(settings::read(db, PRODUCT)?.filter(|p: &String| !p.is_empty())),
    }
}

/// What a bank may send in one go, since a user can have typed any address.
const LARGEST: usize = 128 << 20;
/// What every answer counts for at least, so that a list without an end has one.
const SMALLEST: usize = 32 << 10;

/// Carries messages to the bank through the one door outside.
struct Line {
    app: App,
    left: AtomicUsize,
}

impl Line {
    fn new(app: &App) -> Line {
        Line { app: app.clone(), left: AtomicUsize::new(LARGEST) }
    }

    fn spend(&self, size: usize) {
        self.left.store(self.left.load(Ordering::Relaxed).saturating_sub(size.max(SMALLEST)), Ordering::Relaxed);
    }
}

impl Transport for Line {
    fn send<'a>(&'a self, url: &'a str, message: &'a [u8]) -> BoxFuture<'a, fints_client::Result<Vec<u8>>> {
        Box::pin(async move {
            let io = |e: Error| FinTSError::transport(TransportKind::Io, e.code());
            let request = self.app.outside.typed(reqwest::Method::POST, url).map_err(io)?.header(CONTENT_TYPE, "text/plain").body(BASE64.encode(message));
            let answer = outside::send(request).await.map_err(io)?;
            let mut text = outside::bytes(answer, self.left.load(Ordering::Relaxed)).await.map_err(io)?;
            self.spend(text.len());
            text.retain(|b| !b.is_ascii_whitespace());
            BASE64.decode(text).map_err(|_| FinTSError::InvalidResponse("not base64".into()))
        })
    }
}

/// Codes after which the stored PIN is not used again until the user has been
/// here, because a bank locks the login after three wrong tries.
pub fn needs_user(trouble: &str) -> Option<Error> {
    ["pin_wrong", "access_locked", "access_refused", "confirm_needed"].into_iter().find(|code| *code == trouble).map(Error::Upstream)
}

/// Whether an access is for the login a bank is fetched with. None for a bank
/// that came back from a backup without its access.
pub fn same_login(app: &App, db: &Connection, bank: Id, access: &Value) -> Result<Option<bool>> {
    let sealed: Option<Vec<u8>> = db.query_row("SELECT access FROM bank WHERE id = ?", [bank], |r| r.get(0))?;
    let old = sealed.map(|sealed| app.vault.unseal::<Access>(&sealed)).transpose()?;
    Ok(old.map(|old| access["code"] == old.code && access["login"] == old.login))
}

/// Gets what is new without the user. A bank that wants a confirmation has to
/// wait for them.
pub async fn fetch(app: &App, access: &Value, reach: &Reach) -> Result<Delivery> {
    let access: Access = serde_json::from_value(access.clone())?;
    let state = access.state.as_deref().and_then(|s| SessionState::from_json(s).ok()).ok_or(Error::Upstream("confirm_needed"))?;
    in_time(LIFE, read(app, access, &state, reach, None)).await
}

async fn read(app: &App, mut access: Access, state: &SessionState, reach: &Reach, user: Option<&mut User>) -> Result<Delivery> {
    let client = access.client(app)?;
    let (dialog, step) = jobs::open(&client, &access.credentials(), state).await.map_err(refused)?;
    let mut talk = Talk { dialog, user };
    let delivery = talk.accounts(step, &access.name, reach, app.today()).await;
    let state = talk.dialog.end().await.map_err(refused);
    let (delivery, state) = (delivery?, state?);
    // A bank can move its customers to new logins.
    access.login = state.user_id.to_string();
    access.state = Some(state.to_json().map_err(refused)?);
    Ok(Delivery { access: Some(serde_json::to_value(access)?), ..delivery })
}

struct Talk<'a> {
    dialog: Dialog,
    /// Whoever can confirm, if somebody is there.
    user: Option<&'a mut User>,
}

impl Talk<'_> {
    async fn accounts(&mut self, step: Step<jobs::Opened>, bank: &str, reach: &Reach, today: Date) -> Result<Delivery> {
        let accounts = self.settled(Ok(step)).await?.value.accounts;
        let mut delivery = Delivery { listed: Some(accounts.iter().map(|i| i.key.to_string()).collect()), ..Delivery::default() };
        let mut turned_down = false;
        for info in accounts {
            let reference = info.key.to_string();
            let past = reach.past(&reference, info.iban.as_ref().filter(|_| !is_depot(&info)).map(|i| i.as_str()))?;
            let account = if is_depot(&info) { self.depot(&info).await? } else { self.account(&info, past.since, today).await? };
            // What the bank has given before is missing without it. Some never
            // tell the bookings of an account.
            if past.known && account.as_ref().is_none_or(|a| a.gaps && past.since.is_some()) {
                delivery.trouble = Some("bank_refused");
            }
            match account {
                Some(account) => delivery.accounts.push(Delivered { reference, name: name(&info, bank), ..account }),
                None => turned_down = true,
            }
        }
        if delivery.accounts.is_empty() && turned_down { Err(Error::Upstream("bank_refused")) } else { Ok(delivery) }
    }

    /// None if the bank tells nothing about this account.
    async fn account(&mut self, info: &AccountInfo, since: Option<Date>, today: Date) -> Result<Option<Delivered>> {
        let account = info.account().map_err(refused)?;
        let mut balance = None;
        if info.allows(JobKind::Balance) {
            let step = jobs::balance(&mut self.dialog, &account).await;
            balance = self.allowed(step).await?;
        }
        let mut bookings = None;
        // Most banks want older bookings confirmed. Where nobody can, they come
        // with the next sign-in.
        let shortened = since.is_none() && self.user.is_none();
        if info.allows(JobKind::Transactions) {
            // The library goes back no further than the bank says it can.
            let from = since.unwrap_or_else(|| today.saturating_sub(if shortened { SHORT.days() } else { 10.years() }));
            let step = jobs::transactions(&mut self.dialog, &account, Range::new(from, today), Format::Auto).await;
            bookings = self.allowed(step).await?;
            if bookings.is_none() && since.is_none() && !shortened {
                let from = today.saturating_sub(SHORT.days());
                let step = jobs::transactions(&mut self.dialog, &account, Range::new(from, today), Format::Auto).await;
                bookings = self.allowed(step).await?;
            }
        }
        if balance.is_none() && bookings.is_none() {
            return Ok(None);
        }
        let balance = balance.and_then(|b| b.value);
        let currency = balance.as_ref().map(|b| &b.currency).or(info.currency.as_ref()).map_or("EUR", |c| c.as_str());
        let gaps = (bookings.is_none() || shortened) && info.allows(JobKind::Transactions);
        let entries = bookings.map(|b| b.value.booked).unwrap_or_default();
        Ok(Some(Delivered {
            iban: info.iban.as_ref().map(|i| i.as_str().to_owned()),
            kind: match info.class {
                Some((AccountClass::Checking, _)) => Some("giro"),
                Some((AccountClass::Savings, _)) => Some("sparen"),
                _ => None,
            },
            sort: match info.class {
                Some((AccountClass::FixedDeposit, _)) => Some("festgeld"),
                Some((AccountClass::CreditCard, _)) => Some("kreditkarte"),
                Some((AccountClass::HomeSavings, _)) => Some("bausparen"),
                Some((AccountClass::Insurance, _)) => Some("leben"),
                _ => None,
            },
            currency: currency.to_owned(),
            statement: Statement {
                entries: entries.into_iter().filter_map(entry).collect(),
                balance: balance.and_then(|b| Some((b.date.unwrap_or(today), rounded(b.amount)?))),
                ..Statement::default()
            },
            gaps,
            ..Delivered::default()
        }))
    }

    /// A depot shares its IBAN with the giro account it belongs to, so it goes
    /// without.
    async fn depot(&mut self, info: &AccountInfo) -> Result<Option<Delivered>> {
        if !info.allows(JobKind::Holdings) {
            return Ok(None);
        }
        let step = jobs::holdings(&mut self.dialog, &info.account().map_err(refused)?, None).await;
        let Some(Completed { value, notices }) = self.allowed(step).await? else { return Ok(None) };
        if value.len() > POSITIONS {
            return Err(Error::Upstream("service_unclear"));
        }
        let empty = notices.iter().any(|n| n.kind() == Some(Kind::NotAvailable));
        // The order of the list says nothing about the depot itself.
        let currencies: BTreeSet<&str> = value.iter().filter_map(currency_of).collect();
        let currency = if currencies.contains("EUR") { "EUR" } else { currencies.first().copied().unwrap_or("EUR") };
        // An answer without a single share that does not say so was not
        // understood, and must not sell everything.
        let own = (!value.is_empty() || empty).then(|| holdings(value.iter().filter(|h| currency_of(h).is_none_or(|c| c == currency)), currency));
        let mut depot = Delivered { kind: Some("depot"), currency: currency.to_owned(), holdings: own, ..Delivered::default() };
        for other in currencies.into_iter().filter(|c| *c != currency) {
            depot.lay(other).extend(holdings(value.iter().filter(|h| currency_of(h) == Some(other)), other));
        }
        Ok(Some(depot))
    }

    /// An order the bank does not carry out for one account leaves the others
    /// alone.
    async fn allowed<T: JobValue>(&mut self, step: fints_client::Result<Step<T>>) -> Result<Option<Completed<T>>> {
        match self.settled(step).await {
            Ok(done) => Ok(Some(done)),
            Err(Error::Upstream("bank_refused")) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Takes an order through every confirmation the bank asks for.
    async fn settled<T: JobValue>(&mut self, step: fints_client::Result<Step<T>>) -> Result<Completed<T>> {
        let mut step = step.map_err(refused)?;
        loop {
            let (challenge, resume) = match step {
                Step::Done(done) => {
                    if let Some(user) = &mut self.user {
                        user.busy();
                    }
                    return Ok(done);
                }
                Step::NeedTan(challenge, resume) => (challenge, resume),
                _ => return Err(Error::Upstream("service_unclear")),
            };
            let user = self.user.as_mut().ok_or(Error::Upstream("confirm_needed"))?;
            let next = match user.confirm(&challenge).await? {
                Some(tan) => self.dialog.submit_tan(resume, &tan).await,
                None => self.dialog.poll(resume).await,
            };
            step = next.map_err(refused)?;
        }
    }
}

/// Sorts what a bank turns down into what the user can do about it.
fn refused(e: FinTSError) -> Error {
    match e.bank_error() {
        Some(bank) => tracing::warn!("the bank answered {}", bank.code().code),
        None => tracing::warn!("FinTS: {:?}", e.kind()),
    }
    if e.bank_error().is_some_and(|b| b.codes().iter().any(|c| c.kind() == Kind::ProductNotRegistered)) {
        return Error::Upstream("product_refused");
    }
    Error::Upstream(match e.kind() {
        Category::Credentials(return_code::Credentials::Locked) => "access_locked",
        Category::Credentials(_) => "pin_wrong",
        Category::AuthenticationRefused => "access_refused",
        Category::ScaRequired | Category::SystemId => "confirm_needed",
        Category::Tan if e.bank_error().is_some_and(|b| b.code().kind() == Kind::TanInvalid) => "tan_wrong",
        Category::Tan => "confirm_missed",
        Category::Temporary => "service_down",
        Category::Unsupported | Category::NotPermitted | Category::Rejected => "bank_refused",
        _ => "service_unclear",
    })
}

fn is_depot(info: &AccountInfo) -> bool {
    matches!(info.class, Some((AccountClass::Depot | AccountClass::FundDepot, _)))
}

fn name(info: &AccountInfo, bank: &str) -> String {
    let product = info.product_name.as_deref().map(str::trim).filter(|n| !n.is_empty());
    product.map(str::to_owned).unwrap_or_else(|| {
        let number = info.number.as_deref().unwrap_or_default();
        let last = number.char_indices().rev().nth(3).map_or(number, |(i, _)| &number[i..]);
        format!("{bank} {last}").trim().to_owned()
    })
}

fn entry(t: Transaction) -> Option<Entry> {
    let purpose = t.purpose.unwrap_or_default();
    let name = t.applicant_name.unwrap_or_default();
    let nameless = name.trim().is_empty();
    let names = [name, purpose.clone(), t.posting_text.unwrap_or_default()];
    Some(Entry {
        day: t.date,
        payee: names.into_iter().find(|n| !n.trim().is_empty()).unwrap_or_default(),
        purpose,
        iban: t.applicant_iban.map(|i| i.as_str().to_owned()),
        amount: rounded(t.amount)?,
        reference: t.booking_id,
        nameless,
        ..Entry::default()
    })
}

fn rounded(amount: impl std::fmt::Display) -> Option<i64> {
    cents(&format!("{amount:.2}"))
}

fn currency_of(holding: &SecurityHolding) -> Option<&str> {
    holding.market_value_currency.as_ref().or(holding.price_currency.as_ref()).map(|c| c.as_str())
}

/// A bank lists a share once for every place it is kept at, so these are added
/// up.
fn holdings<'a>(list: impl Iterator<Item = &'a SecurityHolding>, currency: &str) -> Vec<Holding> {
    struct Sum {
        name: String,
        pieces: f64,
        /// Of so many pieces, since a bank can leave out the price of some.
        valued: f64,
        value: f64,
        cost: Option<f64>,
    }
    let mut sums: BTreeMap<String, Sum> = BTreeMap::new();
    for h in list {
        let number = |d: &dyn std::fmt::Display| d.to_string().parse::<f64>().unwrap_or_default();
        let pieces = number(&h.quantity);
        if pieces <= 0.0 {
            continue;
        }
        let value = h.market_value.map(|v| number(&v)).or(h.price.map(|p| number(&p) * pieces));
        // Bonds are counted by face value and give their price in percent.
        let same_currency = h.acquisition_price_currency.as_ref().is_some_and(|c| c.as_str() == currency);
        let cost = h.acquisition_price.filter(|_| same_currency && h.raw["quantity_type"] != "FAMT").map(|p| number(&p) * pieces);
        let name = h.name.trim().to_owned();
        let key = h.isin.as_ref().map(|i| i.as_str()).or(h.wkn.as_ref().map(|w| w.as_str())).unwrap_or(&name).to_owned();
        let sum = sums.entry(key).or_insert(Sum { name, pieces: 0.0, valued: 0.0, value: 0.0, cost: Some(0.0) });
        sum.pieces += pieces;
        if let Some(value) = value {
            sum.valued += pieces;
            sum.value += value;
        }
        sum.cost = sum.cost.zip(cost).map(|(a, b)| a + b);
    }
    let holding = |(isin, s): (String, Sum)| Holding {
        isin,
        name: s.name,
        pieces: s.pieces,
        price: (s.valued > 0.0).then_some(s.value / s.valued),
        paid: s.cost.map(|c| c / s.pieces),
    };
    sums.into_iter().map(holding).collect()
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use jiff::civil::date;

    use super::*;

    #[tokio::test]
    async fn a_bank_has_only_so_much_to_say_in_one_go() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let router = Router::new().fallback(|| async { BASE64.encode("more") });
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let line = Line::new(&App::in_memory(|| date(2026, 12, 22)).unwrap().instead(&url));
        let send = async || line.send("https://fints.example.com/", b"next").await;
        assert_eq!(send().await.unwrap(), b"more");
        for _ in 0..LARGEST / SMALLEST - 2 {
            line.spend(1);
        }
        assert!(send().await.is_ok());
        assert!(send().await.is_err());
    }
}

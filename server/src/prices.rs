//! What coins and shares cost, from sources that ask for no account.

use std::collections::{HashMap, HashSet};
use std::io::Read;

use axum::Json;
use axum::extract::{Extension, Path, State};
use flate2::read::GzDecoder;
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use rusqlite::{Connection, params};
use serde::Deserialize;

use crate::app::App;
use crate::auth::Who;
use crate::calendar::{day_of, days_later};
use crate::error::{Error, Result};
use crate::ways::remember_worth;
use crate::{outside, rates, settings};

/// CoinGecko, which wants to be named wherever its prices are shown.
const COINS: &str = "https://api.coingecko.com/api/v3/coins/markets";

/// The trades of gettex in Munich, public a quarter of an hour later. Every
/// file covers fifteen minutes. They are free for private use.
const TRADES: &str = "https://erdk.bayerische-boerse.de:8000/delayed-data/MUNC-MUND/posttrade";
const SLOT: i64 = 15 * 60;
const DELAY: i64 = 30 * 60;
/// How many files to go back for a share that is seldom traded.
const FILES: i64 = 12;

/// The last price of an earlier day, unless that was long ago.
pub const BEFORE: &str = "SELECT price FROM course WHERE what = ?1 AND day < ?2 AND day >= date(?2, '-7 days') ORDER BY day DESC LIMIT 1";

/// Asks for the coins again once their prices are half an hour old.
pub async fn refresh_coins(app: &App) -> Result {
    let sql = "SELECT coalesce(max(julianday(at)) < julianday(?), 1) FROM coin_price";
    let due: bool = app.db().query_row(sql, [Timestamp::now() - 30.minutes()], |r| r.get(0))?;
    if due { coins(app, vec![]).await } else { Ok(()) }
}

/// Gets the prices of coins the app has not seen before.
pub async fn meet(app: &App, signs: Vec<String>) -> Result {
    let known = "SELECT NOT EXISTS (SELECT value FROM json_each(?) EXCEPT SELECT sign FROM coin_price)";
    let known = app.db().query_row(known, [serde_json::to_string(&signs)?], |r| r.get(0))?;
    if known { Ok(()) } else { coins(app, signs).await }
}

#[derive(Deserialize)]
struct Market {
    symbol: String,
    name: String,
    current_price: Option<f64>,
    price_change_percentage_24h: Option<f64>,
}

/// Asks once for everything somebody holds and for `more`.
async fn coins(app: &App, more: Vec<String>) -> Result {
    let mut signs: HashSet<String> = more.into_iter().collect();
    signs.extend(app.db().prepare("SELECT DISTINCT sign FROM coin")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?);
    if signs.is_empty() {
        return Ok(());
    }
    let used: Vec<&str> = signs.iter().map(String::as_str).collect();
    if let Err(e) = rates::refresh(app, &used).await {
        tracing::warn!("rates for prices: {}", e.code());
    }
    let (main, money) = {
        let db = app.db();
        let money: Vec<(String, f64)> = signs.iter().filter_map(|s| Some((s.clone(), rates::factor(&db, s).ok()?))).collect();
        (rates::main(&db)?, money)
    };
    signs.retain(|s| money.iter().all(|m| m.0 != *s));
    // CoinGecko has no prices in these two.
    let quote = if matches!(main.as_str(), "RON" | "ISK") { "EUR" } else { &main };
    let markets: Vec<Market> = if signs.is_empty() {
        vec![]
    } else {
        let mut symbols: Vec<String> = signs.iter().map(|s| s.to_lowercase()).collect();
        symbols.sort();
        let query = [("vs_currency", quote.to_lowercase()), ("symbols", symbols.join(",")), ("include_tokens", "top".into()), ("per_page", "250".into())];
        outside::json(app.outside.get(COINS).query(&query)).await?
    };
    app.write(&Who::owner(), |db| {
        let (today, factor) = (app.today(), rates::factor(db, quote)?);
        for (sign, price) in money {
            price_coin(db, &sign, &sign, price, today)?;
        }
        let mut done = HashSet::new();
        for market in markets {
            let sign = market.symbol.to_uppercase();
            let Some(price) = market.current_price.map(|p| p * factor) else { continue };
            // The larger coin comes first where two share a sign.
            if !signs.contains(&sign) || !done.insert(sign.clone()) {
                continue;
            }
            price_coin(db, &sign, &market.name, price, today)?;
            if let Some(percent) = market.price_change_percentage_24h.filter(|p| *p > -100.0) {
                let before = price / (1.0 + percent / 100.0);
                db.execute("INSERT OR IGNORE INTO course VALUES (?, ?, ?)", params![sign, days_later(today, -1), before])?;
            }
        }
        remember_worth(db, today)
    })
}

fn price_coin(db: &Connection, sign: &str, name: &str, price: f64, today: Date) -> Result {
    db.execute("INSERT OR REPLACE INTO coin_price VALUES (?, ?, ?, ?)", params![sign, name, price, Timestamp::now()])?;
    note(db, sign, today, price)
}

/// Keeps what something cost on a day. The last price of a day stays.
pub fn note(db: &Connection, what: &str, day: Date, price: f64) -> Result {
    db.execute("INSERT OR REPLACE INTO course VALUES (?, ?, ?)", params![what, day, price])?;
    Ok(())
}

/// Brings shares and funds to the price of their last trade, once an hour. What
/// is not traded in Munich keeps the price its bank gave.
pub async fn refresh_shares(app: &App) -> Result {
    let newest = (Timestamp::now().as_second() - DELAY) / SLOT * SLOT;
    let (mut wanted, read, main) = {
        let db = app.db();
        let wanted = db.prepare("SELECT DISTINCT isin FROM holding")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<HashSet<String>>>()?;
        (wanted, settings::read(&db, "trades_read")?.unwrap_or(0), rates::main(&db)?)
    };
    if wanted.is_empty() || newest - read < 4 * SLOT {
        return Ok(());
    }
    if main != "EUR" {
        rates::refresh(app, &[]).await?;
    }
    let mut found = vec![];
    for slot in (0..FILES).map(|back| newest - back * SLOT).take_while(|slot| *slot > read) {
        let at = Timestamp::from_second(slot)?;
        for (isin, price) in trades(app, at, &wanted).await? {
            wanted.remove(&isin);
            found.push((isin, at, price));
        }
        if wanted.is_empty() {
            break;
        }
    }
    settings::write(&app.db(), "trades_read", &newest)?;
    if found.is_empty() {
        return Ok(());
    }
    app.write(&Who::owner(), |db| {
        let factor = rates::factor(db, "EUR")?;
        for (isin, at, price) in found {
            let price = price * factor;
            // Bonds are traded in percent and a split changes what a piece is.
            // Then the bank knows better.
            let sql = "UPDATE holding SET price = ?1, traded_at = ?3 WHERE isin = ?2 AND (price <= 0 OR ?1 BETWEEN price / 2 AND price * 2)";
            if db.execute(sql, params![price, isin, at])? > 0 {
                note(db, &isin, day_of(at), price)?;
            }
        }
        remember_worth(db, app.today())
    })
}

/// The last price of each wanted share in the file that ends at a moment.
async fn trades(app: &App, end: Timestamp, wanted: &HashSet<String>) -> Result<HashMap<String, f64>> {
    let url = format!("{TRADES}/posttrade.{}.mund.csv.gz", end.strftime("%Y%m%d.%H.%M"));
    let response = outside::reach(app.outside.get(&url)).await?;
    // There is no file for the time the exchange is closed.
    if response.status().as_u16() == 404 {
        return Ok(HashMap::new());
    }
    let packed = response.error_for_status().map_err(|_| Error::Upstream("service_down"))?.bytes().await.map_err(|_| Error::Upstream("service_down"))?;
    let mut text = String::new();
    GzDecoder::new(&packed[..]).read_to_string(&mut text).map_err(|_| Error::Upstream("service_unclear"))?;
    let mut last: HashMap<String, (String, f64)> = HashMap::new();
    for line in text.lines() {
        let mut parts = line.split(',');
        let (Some(isin), Some(time), Some("EUR"), Some(Ok(price))) = (parts.next(), parts.next(), parts.next(), parts.next().map(str::parse)) else { continue };
        if price > 0.0 && wanted.contains(isin) && last.get(isin).is_none_or(|l| l.0.as_str() <= time) {
            last.insert(isin.to_owned(), (time.to_owned(), price));
        }
    }
    Ok(last.into_iter().map(|(isin, (_, price))| (isin, price)).collect())
}

/// What a coin or a share the user holds has cost, day by day.
pub async fn course(State(app): State<App>, Extension(who): Extension<Who>, Path(what): Path<String>) -> Result<Json<Vec<(Date, f64)>>> {
    let db = app.read(&who)?;
    let held = "SELECT EXISTS (SELECT 1 FROM coin WHERE sign = ?1 AND account_id IN temp.visible)
                    OR EXISTS (SELECT 1 FROM holding WHERE isin = ?1 AND account_id IN temp.visible)";
    if !db.query_row(held, [&what], |r| r.get(0))? {
        return Err(Error::NotFound);
    }
    let mut read = db.prepare("SELECT day, price FROM course WHERE what = ? ORDER BY day")?;
    let days = read.query_map([&what], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(Json(days))
}

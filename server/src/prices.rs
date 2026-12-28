//! What coins and shares cost, from sources that ask for no account.

use std::collections::{HashMap, HashSet};
use std::io::Read;

use flate2::read::GzDecoder;
use jiff::{Timestamp, ToSpan};
use rusqlite::{Connection, params};
use serde::Deserialize;

use crate::app::App;
use crate::auth::Who;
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
    let markets: Result<Vec<Market>> = if signs.is_empty() {
        Ok(vec![])
    } else {
        let mut symbols: Vec<String> = signs.iter().map(|s| s.to_lowercase()).collect();
        symbols.sort();
        let query = [("vs_currency", quote.to_lowercase()), ("symbols", symbols.join(",")), ("include_tokens", "top".into()), ("per_page", "250".into())];
        outside::json(app.outside.get(COINS).query(&query)).await
    };
    app.write(&Who::owner(), |db| {
        let factor = rates::factor(db, quote)?;
        for (sign, price) in money {
            price_coin(db, &sign, &sign, price)?;
        }
        let mut done = HashSet::new();
        for market in markets.iter().flatten() {
            let sign = market.symbol.to_uppercase();
            let Some(price) = market.current_price.map(|p| p * factor) else { continue };
            // The larger coin comes first where two share a sign.
            if !signs.contains(&sign) || !done.insert(sign.clone()) {
                continue;
            }
            price_coin(db, &sign, &market.name, price)?;
        }
        remember_worth(db, app.today())
    })?;
    markets.map(drop)
}

fn price_coin(db: &Connection, sign: &str, name: &str, price: f64) -> Result {
    db.execute("INSERT OR REPLACE INTO coin_price VALUES (?, ?, ?, ?)", params![sign, name, price, Timestamp::now()])?;
    Ok(())
}

/// Brings shares and funds to the price of their last trade, once an hour. What
/// is not traded in Munich keeps the price its bank gave.
pub async fn refresh_shares(app: &App) -> Result {
    let newest = (Timestamp::now().as_second() - DELAY) / SLOT * SLOT;
    let (mut wanted, read, main) = {
        let db = app.db();
        let wanted =
            db.prepare("SELECT DISTINCT isin FROM holding WHERE pieces <> 0")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<HashSet<String>>>()?;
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
            db.execute(sql, params![price, isin, at])?;
        }
        remember_worth(db, app.today())
    })
}

/// A file has the trades of one minute and takes a few hundred kilobytes.
const PACKED: usize = 16 << 20;
const UNPACKED: u64 = 128 << 20;

/// A small file can hold any amount of text, so more than `largest` is an error.
fn unpacked(packed: &[u8], largest: u64) -> Result<String> {
    let mut text = String::new();
    let read = GzDecoder::new(packed).take(largest + 1).read_to_string(&mut text);
    if read.is_ok_and(|size| size as u64 <= largest) { Ok(text) } else { Err(Error::Upstream("service_unclear")) }
}

/// The last price of each wanted share in the file that ends at a moment.
async fn trades(app: &App, end: Timestamp, wanted: &HashSet<String>) -> Result<HashMap<String, f64>> {
    let url = format!("{TRADES}/posttrade.{}.mund.csv.gz", end.strftime("%Y%m%d.%H.%M"));
    let response = outside::reach(app.outside.get(&url)).await?;
    // There is no file for the time the exchange is closed.
    if response.status().as_u16() == 404 {
        return Ok(HashMap::new());
    }
    let text = unpacked(&outside::bytes(outside::accept(response)?, PACKED).await?, UNPACKED)?;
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

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    #[test]
    fn a_small_file_that_unpacks_to_too_much_is_turned_down() {
        let mut packed = GzEncoder::new(vec![], Compression::best());
        packed.write_all(&[b'x'; 100_000]).unwrap();
        let packed = packed.finish().unwrap();
        assert_eq!(unpacked(&packed, 100_000).unwrap().len(), 100_000);
        assert_eq!(unpacked(&packed, 99_999).unwrap_err().code(), "service_unclear");
    }
}

//! Turns foreign amounts into the main currency with the daily rates of the
//! European Central Bank, and of the National Bank of Ukraine for the hryvnia.

use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::error::{Error, Result};
use crate::{outside, settings};

const DAILY: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
const HRYVNIA: &str = "https://bank.gov.ua/NBUStatService/v1/statdirectory/exchange?valcode=EUR&json";

#[derive(Serialize, Deserialize)]
struct Rates {
    /// The day the app asked, which on a weekend is later than the rates.
    asked: String,
    per_euro: HashMap<String, f64>,
}

/// The currency everything is shown in.
pub fn main(db: &Connection) -> Result<String> {
    Ok(settings::read(db, "currency")?.unwrap_or_else(|| "EUR".into()))
}

/// Three letters for a currency that somebody may have written with its sign.
pub fn code(written: &str) -> Option<String> {
    let written = written.trim().to_uppercase();
    match written.as_str() {
        "€" | "EURO" => Some("EUR".into()),
        "$" | "US$" => Some("USD".into()),
        "£" => Some("GBP".into()),
        _ => (written.len() == 3 && written.bytes().all(|b| b.is_ascii_uppercase())).then_some(written),
    }
}

/// Whether the currency is fixed, because there are accounts or amounts that
/// were written down in it.
pub fn settled(db: &Connection) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM account) OR EXISTS (SELECT 1 FROM setting WHERE key = 'currency')
                   AND (EXISTS (SELECT 1 FROM contract) OR EXISTS (SELECT 1 FROM loan) OR EXISTS (SELECT 1 FROM category WHERE monthly_limit IS NOT NULL)
                        OR EXISTS (SELECT 1 FROM project WHERE budget IS NOT NULL))";
    Ok(db.query_row(sql, [], |r| r.get(0))?)
}

/// The first accounts decide. The euro goes first, and then the currency most of
/// them have.
pub fn settle<'a>(db: &Connection, currencies: impl Iterator<Item = &'a str>) -> Result {
    if settled(db)? {
        return Ok(());
    }
    let list: Vec<&str> = currencies.collect();
    let main = list.iter().rev().max_by_key(|c| (**c == "EUR", list.iter().filter(|other| other == c).count()));
    main.map_or(Ok(()), |main| settings::write(db, "currency", main))
}

/// Lets the next account decide again once nothing is left of the last ones.
pub fn unsettle(db: &Connection) -> Result {
    if !settled(db)? {
        db.execute("DELETE FROM setting WHERE key = 'currency'", [])?;
    }
    Ok(())
}

/// Whether the rates have been fetched before.
pub fn at_hand(db: &Connection) -> Result<bool> {
    Ok(settings::read::<Rates>(db, "rates")?.is_some())
}

/// What one unit of a currency is worth in the main one. London counts shares
/// in pence.
pub fn factor(db: &Connection, currency: &str) -> Result<f64> {
    if matches!(currency, "GBX" | "GBp") {
        return Ok(factor(db, "GBP")? / 100.0);
    }
    let main = main(db)?;
    if currency == main {
        return Ok(1.0);
    }
    let rates: Option<Rates> = settings::read(db, "rates")?;
    let per_euro = |c: &str| if c == "EUR" { Some(1.0) } else { rates.as_ref()?.per_euro.get(c).copied() };
    per_euro(&main).zip(per_euro(currency)).map(|(m, c)| m / c).ok_or(Error::Upstream("currency_unknown"))
}

/// Fetches the rates, at most once a day. The European Central Bank leaves out
/// the hryvnia, which is asked for elsewhere where it is the main currency or
/// among the `used` ones.
pub async fn refresh(app: &App, used: &[&str]) -> Result {
    let today = app.today().to_string();
    let (known, main) = {
        let db = app.db();
        (settings::read::<Rates>(&db, "rates")?, main(&db)?)
    };
    let hryvnia = main == "UAH" || used.contains(&"UAH");
    let last = known.as_ref().and_then(|r| r.per_euro.get("UAH").copied());
    let current = known.filter(|r| r.asked == today);
    if current.is_some() && (!hryvnia || last.is_some()) {
        return Ok(());
    }
    let mut per_euro = match current {
        Some(rates) => rates.per_euro,
        None => read(&outside::text(app.outside.get(DAILY)).await?).ok_or(Error::Upstream("service_unclear"))?,
    };
    let mut done = Ok(());
    if hryvnia {
        let rate = hryvnias(app).await;
        if let Some(rate) = rate.as_ref().ok().copied().or(last) {
            per_euro.insert("UAH".into(), rate);
        }
        done = rate.map(drop);
    }
    settings::write(&app.db(), "rates", &Rates { asked: today, per_euro })?;
    done
}

/// How many of them one euro is worth.
async fn hryvnias(app: &App) -> Result<f64> {
    #[derive(Deserialize)]
    struct Rate {
        rate: f64,
    }
    let euro: Vec<Rate> = outside::json(app.outside.get(HRYVNIA)).await?;
    euro.first().map(|r| r.rate).ok_or(Error::Upstream("service_unclear"))
}

/// Reads the `Cube` elements that carry a currency and its rate.
fn read(xml: &str) -> Option<HashMap<String, f64>> {
    let mut reader = Reader::from_str(xml);
    let mut found = HashMap::new();
    let attribute = |e: &BytesStart, name: &str| Some(e.try_get_attribute(name).ok()??.value.into_owned());
    loop {
        match reader.read_event().ok()? {
            Event::Empty(e) => {
                if let (Some(currency), Some(rate)) = (attribute(&e, "currency"), attribute(&e, "rate")) {
                    found.insert(currency, rate.parse().ok()?);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    (!found.is_empty()).then_some(found)
}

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

/// The first account decides, as long as nothing has been written down yet.
pub fn settle(db: &Connection, currency: &str) -> Result {
    let used = "SELECT EXISTS (SELECT 1 FROM account)";
    if db.query_row(used, [], |r| r.get(0))? { Ok(()) } else { settings::write(db, "currency", &currency) }
}

/// What one unit of a currency is worth in the main one.
pub fn factor(db: &Connection, currency: &str) -> Result<f64> {
    let main = main(db)?;
    if currency == main {
        return Ok(1.0);
    }
    let rates: Option<Rates> = settings::read(db, "rates")?;
    let per_euro = |c: &str| if c == "EUR" { Some(1.0) } else { rates.as_ref()?.per_euro.get(c).copied() };
    per_euro(&main).zip(per_euro(currency)).map(|(m, c)| m / c).ok_or(Error::Upstream("currency_unknown"))
}

/// Fetches the rates, at most once a day.
pub async fn refresh(app: &App) -> Result {
    let today = app.today().to_string();
    if settings::read::<Rates>(&app.db(), "rates")?.is_some_and(|r| r.asked == today) {
        return Ok(());
    }
    let per_euro = read(&outside::text(app.outside.get(DAILY)).await?).ok_or(Error::Upstream("service_unclear"))?;
    settings::write(&app.db(), "rates", &Rates { asked: today, per_euro })
}

/// Adds the hryvnia, which the European Central Bank leaves out.
pub async fn hryvnia(app: &App) -> Result {
    #[derive(Deserialize)]
    struct Rate {
        rate: f64,
    }
    let Some(mut rates) = settings::read::<Rates>(&app.db(), "rates")?.filter(|r| !r.per_euro.contains_key("UAH")) else { return Ok(()) };
    let euro: Vec<Rate> = outside::json(app.outside.get(HRYVNIA)).await?;
    rates.per_euro.insert("UAH".into(), euro.first().ok_or(Error::Upstream("service_unclear"))?.rate);
    settings::write(&app.db(), "rates", &rates)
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

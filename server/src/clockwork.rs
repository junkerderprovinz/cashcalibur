//! What the app does by itself while nobody is looking.

use std::time::Duration;

use jiff::{Timestamp, ZonedDateTime};

use crate::app::App;
use crate::error::Result;
use crate::{ki, prices, receipts, ways};

pub use crate::backups::back_up;
pub use crate::push::tell;

const BANKS: Duration = Duration::from_secs(60);
const PRICES: Duration = Duration::from_secs(10 * 60);
const CHORES: Duration = Duration::from_secs(10 * 60);

/// Four rounds side by side, so that a slow service only holds up its own.
pub async fn run(app: App) {
    let banks = async {
        loop {
            note("fetch the banks", fetch_banks(&app).await);
            tokio::time::sleep(BANKS).await;
        }
    };
    let prices = async {
        loop {
            follow_prices(&app).await;
            tokio::time::sleep(PRICES).await;
        }
    };
    let chores = async {
        loop {
            note("back up", back_up(&app, ZonedDateTime::now().datetime()).await);
            note("tell the news", tell(&app, ZonedDateTime::now().datetime()).await);
            note("clear old receipts", receipts::tidy(&app).await);
            tokio::time::sleep(CHORES).await;
        }
    };
    tokio::join!(ki::look::watch(app.clone()), banks, prices, chores);
}

fn note(what: &str, done: Result) {
    if let Err(e) = done {
        tracing::warn!("{what}: {}", e.code());
    }
}

pub async fn follow_prices(app: &App) {
    note("fetch the prices of coins", prices::refresh_coins(app).await);
    note("fetch the prices of shares", prices::refresh_shares(app).await);
}

/// After most errors a FinTS bank waits for the user, because a stored PIN tried
/// over and over locks the login. A bank from a backup without its access waits
/// as well, only addresses need none.
async fn fetch_banks(app: &App) -> Result {
    let due: Vec<String> = {
        let db = app.db();
        let mut read = db.prepare(
            "SELECT name FROM bank WHERE (due_at IS NULL OR julianday(due_at) <= julianday(?))
             AND (access IS NOT NULL OR way = 'address')
             AND (way <> 'fints' OR trouble IS NULL OR trouble IN ('service_down', 'product_missing'))",
        )?;
        read.query_map([Timestamp::now()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    for bank in due {
        note(&format!("fetch {bank}"), ways::refresh(app, &bank).await);
    }
    Ok(())
}

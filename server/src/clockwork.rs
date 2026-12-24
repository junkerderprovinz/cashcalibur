//! What the app does by itself while nobody is looking.

use std::time::Duration;

use jiff::Timestamp;

use crate::app::App;
use crate::error::Result;
use crate::{ki, prices, ways};

const BANKS: Duration = Duration::from_secs(60);
const PRICES: Duration = Duration::from_secs(10 * 60);

pub async fn run(app: App) {
    tokio::spawn(ki::look::watch(app.clone()));
    let prices = app.clone();
    tokio::spawn(async move {
        loop {
            follow_prices(&prices).await;
            tokio::time::sleep(PRICES).await;
        }
    });
    loop {
        if let Err(e) = fetch_banks(&app).await {
            tracing::warn!("fetch the banks: {}", e.code());
        }
        tokio::time::sleep(BANKS).await;
    }
}

pub async fn follow_prices(app: &App) {
    if let Err(e) = prices::refresh_coins(app).await {
        tracing::warn!("fetch the prices of coins: {}", e.code());
    }
    if let Err(e) = prices::refresh_shares(app).await {
        tracing::warn!("fetch the prices of shares: {}", e.code());
    }
}

/// After most errors a FinTS bank waits for the user, because a stored PIN tried
/// over and over locks the login.
async fn fetch_banks(app: &App) -> Result {
    let due: Vec<String> = {
        let db = app.db();
        let mut read = db.prepare(
            "SELECT name FROM bank WHERE (due_at IS NULL OR julianday(due_at) <= julianday(?))
             AND (way <> 'fints' OR trouble IS NULL OR trouble IN ('service_down', 'product_missing'))",
        )?;
        read.query_map([Timestamp::now()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    for bank in due {
        if let Err(e) = ways::refresh(app, &bank).await {
            tracing::warn!("fetch {bank}: {}", e.code());
        }
    }
    Ok(())
}

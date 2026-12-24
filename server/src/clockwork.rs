//! What the app does by itself while nobody is looking.

use std::time::Duration;

use jiff::{Timestamp, ToSpan, ZonedDateTime};

use crate::app::App;
use crate::error::Result;
use crate::{receipts, ways};

pub use crate::backups::back_up;
pub use crate::push::tell;

const LOOK: Duration = Duration::from_secs(10 * 60);

pub async fn run(app: App) {
    loop {
        if let Err(e) = fetch_banks(&app).await {
            tracing::warn!("fetch the banks: {}", e.code());
        }
        if let Err(e) = back_up(&app, ZonedDateTime::now().datetime()).await {
            tracing::warn!("back up: {}", e.code());
        }
        if let Err(e) = tell(&app, ZonedDateTime::now().datetime()).await {
            tracing::warn!("tell the news: {}", e.code());
        }
        if let Err(e) = receipts::tidy(&app).await {
            tracing::warn!("clear old receipts: {}", e.code());
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// Most banks allow four fetches a day without the user.
async fn fetch_banks(app: &App) -> Result {
    let due: Vec<String> = {
        let db = app.db();
        let mut read = db.prepare("SELECT name FROM bank WHERE access IS NOT NULL AND (synced_at IS NULL OR julianday(synced_at) < julianday(?))")?;
        read.query_map([Timestamp::now() - 6.hours()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    for bank in due {
        if let Err(e) = ways::refresh(app, &bank).await {
            tracing::warn!("fetch {bank}: {}", e.code());
        }
    }
    Ok(())
}

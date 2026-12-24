//! What the app does by itself while nobody is looking.

use std::time::Duration;

use jiff::Timestamp;

use crate::app::App;
use crate::error::Result;
use crate::ways;

const LOOK: Duration = Duration::from_secs(60);

pub async fn run(app: App) {
    loop {
        if let Err(e) = fetch_banks(&app).await {
            tracing::warn!("fetch the banks: {}", e.code());
        }
        tokio::time::sleep(LOOK).await;
    }
}

async fn fetch_banks(app: &App) -> Result {
    let due: Vec<String> = {
        let db = app.db();
        let mut read = db.prepare("SELECT name FROM bank WHERE due_at IS NULL OR julianday(due_at) <= julianday(?)")?;
        read.query_map([Timestamp::now()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    for bank in due {
        if let Err(e) = ways::refresh(app, &bank).await {
            tracing::warn!("fetch {bank}: {}", e.code());
        }
    }
    Ok(())
}

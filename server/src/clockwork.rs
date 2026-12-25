//! What the app does by itself while nobody is looking.

use std::future::Future;
use std::time::Duration;

use jiff::{Timestamp, ZonedDateTime};
use rusqlite::params;

use crate::app::App;
use crate::auth;
use crate::error::Result;
use crate::ids::Id;
use crate::{prices, receipts, ways};

pub use crate::backups::back_up;
pub use crate::ki::look::watch;
pub use crate::push::tell;

/// Only waited for after a panic, since the assistant watches without end.
const LOOKS: Duration = Duration::from_secs(60);
const BANKS: Duration = Duration::from_secs(60);
const PRICES: Duration = Duration::from_secs(10 * 60);
const CHORES: Duration = Duration::from_secs(10 * 60);

/// Four rounds side by side, so that a slow service only holds up its own.
pub async fn run(app: App) {
    tokio::join!(
        round(LOOKS, || watch(app.clone())),
        round(BANKS, || fetch_banks(app.clone())),
        round(PRICES, || {
            let app = app.clone();
            async move { follow_prices(&app).await }
        }),
        round(CHORES, || chores(app.clone())),
    );
}

/// Does something over and over. A panic costs one turn and not the rest.
async fn round<F: Future<Output = ()> + Send + 'static>(pause: Duration, turn: impl Fn() -> F) {
    loop {
        if let Err(e) = tokio::spawn(turn()).await {
            tracing::error!("a turn broke off: {e}");
        }
        tokio::time::sleep(pause).await;
    }
}

async fn chores(app: App) {
    note("end old sessions", auth::sweep(&app));
    note("back up", back_up(&app, ZonedDateTime::now().datetime()).await);
    note("tell the news", tell(&app, ZonedDateTime::now().datetime()).await);
    note("clear old receipts", receipts::tidy(&app).await);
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

async fn fetch_banks(app: App) {
    match due(&app) {
        Ok(banks) => {
            for bank in banks {
                note("fetch a bank", ways::refresh(&app, bank).await);
            }
        }
        Err(e) => note("find the banks to fetch", Err(e)),
    }
}

/// After most errors a FinTS bank waits for the user, because a stored PIN tried
/// over and over locks the login. A bank from a backup without its access waits
/// as well, only addresses need none.
fn due(app: &App) -> Result<Vec<Id>> {
    let db = app.db();
    let mut read = db.prepare(
        "SELECT id FROM bank WHERE (due_at IS NULL OR julianday(due_at) <= julianday(?1))
         AND (access IS NOT NULL OR way = 'address')
         AND (way <> 'fints' OR trouble IS NULL OR trouble IN ('service_down', 'service_busy', 'product_missing', 'currency_unknown')
              OR trouble IN ('bank_refused', 'service_unclear') AND refusals < ?2)",
    )?;
    Ok(read.query_map(params![Timestamp::now(), ways::fints::TRIES], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[tokio::test]
    async fn a_round_goes_on_after_a_panic() {
        let turns = Arc::new(AtomicUsize::new(0));
        let turn = || {
            let turns = turns.clone();
            async move { assert!(turns.fetch_add(1, Ordering::Relaxed) > 0, "the first one") }
        };
        let _ = tokio::time::timeout(Duration::from_millis(500), round(Duration::from_millis(1), turn)).await;
        assert!(turns.load(Ordering::Relaxed) > 1);
    }
}

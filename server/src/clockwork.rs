//! What the app does by itself while nobody is looking.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jiff::{Timestamp, ZonedDateTime};
use rusqlite::params;
use tokio::task::JoinHandle;

use crate::app::{App, Closing};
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

/// Whose banks are being fetched.
type Busy = Arc<Mutex<HashMap<i64, JoinHandle<()>>>>;

/// Four rounds side by side, so that a slow service only holds up its own. What
/// is under way when the app closes is finished, except for the watch.
pub async fn run(app: App) {
    let busy = Busy::default();
    let closing = app.closing();
    let watched = || {
        let (app, mut closing) = (app.clone(), app.closing());
        async move {
            tokio::select! {
                () = watch(app) => {}
                _ = closing.begun() => {}
            }
        }
    };
    tokio::join!(
        round(LOOKS, closing.clone(), watched),
        round(BANKS, closing.clone(), || fetch_banks(app.clone(), busy.clone())),
        round(PRICES, closing.clone(), || {
            let app = app.clone();
            async move { follow_prices(&app).await }
        }),
        round(CHORES, closing, || chores(app.clone())),
    );
}

/// Does something over and over until the app closes. A panic costs one turn and
/// not the rest.
async fn round<F: Future<Output = ()> + Send + 'static>(pause: Duration, mut closing: Closing, turn: impl Fn() -> F) {
    loop {
        unbroken(turn()).await;
        if tokio::time::timeout(pause, closing.begun()).await.is_ok() {
            return;
        }
    }
}

async fn unbroken(turn: impl Future<Output = ()> + Send + 'static) {
    if let Err(e) = tokio::spawn(turn).await {
        tracing::error!("a turn broke off: {e}");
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

/// Begins to fetch for everybody whose last fetch is over. Nobody waits for the
/// slow bank of somebody else.
async fn fetch_banks(app: App, busy: Busy) {
    let due = match due(&app) {
        Ok(due) => due,
        Err(e) => return note("find the banks to fetch", Err(e)),
    };
    let mut busy = busy.lock().unwrap_or_else(PoisonError::into_inner);
    busy.retain(|_, work| !work.is_finished());
    for (holder, banks) in due {
        busy.entry(holder).or_insert_with(|| {
            let app = app.clone();
            tokio::spawn(unbroken(async move {
                for bank in banks {
                    note("fetch a bank", ways::refresh(&app, bank).await);
                }
            }))
        });
    }
}

/// After most errors a FinTS bank waits for the user, because a stored PIN tried
/// over and over locks the login. A bank from a backup without its access waits
/// as well, only addresses need none.
fn due(app: &App) -> Result<BTreeMap<i64, Vec<Id>>> {
    let db = app.db();
    let mut read = db.prepare(
        "SELECT holder, id FROM bank WHERE (due_at IS NULL OR julianday(due_at) <= julianday(?1))
         AND (access IS NOT NULL OR way = 'address')
         AND (way <> 'fints' OR trouble IS NULL OR trouble IN ('service_down', 'service_busy', 'product_missing', 'currency_unknown')
              OR trouble IN ('bank_refused', 'service_unclear') AND refusals < ?2)",
    )?;
    let mut due: BTreeMap<i64, Vec<Id>> = BTreeMap::new();
    let mut rows = read.query(params![Timestamp::now(), ways::fints::TRIES])?;
    while let Some(r) = rows.next()? {
        due.entry(r.get(0)?).or_default().push(r.get(1)?);
    }
    Ok(due)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[tokio::test]
    async fn a_round_goes_on_after_a_panic() {
        let app = App::in_memory(|| jiff::civil::date(2026, 12, 22)).unwrap();
        let turns = Arc::new(AtomicUsize::new(0));
        let turn = || {
            let turns = turns.clone();
            async move { assert!(turns.fetch_add(1, Ordering::Relaxed) > 0, "the first one") }
        };
        let _ = tokio::time::timeout(Duration::from_millis(500), round(Duration::from_millis(1), app.closing(), turn)).await;
        assert!(turns.load(Ordering::Relaxed) > 1);
    }
}

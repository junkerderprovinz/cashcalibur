use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use super::caller::Caller;
use super::limits::Key;
use super::login::trying;
use super::refusal::Refusal;
use crate::app::App;

/// How long a sign-in waits for the ones before it.
const PATIENCE: Duration = Duration::from_secs(5);
/// How many sign-ins from one address, or of one person on the browsers that are
/// known, wait at once. More of them would leave nobody else a turn in time.
const PLACES: usize = 5;

/// Whose sign-ins wait or have their turn.
#[derive(Default)]
pub struct Waiting(Mutex<Vec<Key>>);

impl Waiting {
    fn list(&self) -> MutexGuard<'_, Vec<Key>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A place in the queue, which is free again once this is dropped.
pub struct Place {
    app: App,
    key: Key,
}

impl Place {
    pub fn find(app: &App, caller: &Caller) -> Result<Place, Refusal> {
        Place::of(app, trying(app, caller)?.swap_remove(0))
    }

    fn of(app: &App, key: Key) -> Result<Place, Refusal> {
        let mut waiting = app.door.waiting.list();
        if waiting.iter().filter(|k| **k == key).count() >= PLACES {
            return Err(Refusal::Throttled(PATIENCE));
        }
        waiting.push(key.clone());
        Ok(Place { app: app.clone(), key })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut waiting = self.app.door.waiting.list();
        if let Some(at) = waiting.iter().position(|k| *k == self.key) {
            waiting.swap_remove(at);
        }
    }
}

/// Waits for the end of a pause that only others have caused, where there is a
/// place to wait. More places would give those who guess more tries.
pub async fn outlast(app: &App, keys: &[Key]) {
    let pause = app.door.limits.pause_of_others(keys);
    if !pause.is_zero()
        && let Ok(_place) = Place::of(app, Key::Strangers)
    {
        tokio::time::sleep(pause).await;
    }
}

/// Runs work that checks passwords, one at a time and beside the other
/// requests. It keeps its turn even if the caller hangs up.
pub async fn in_turn<T: Send + 'static>(app: &App, place: Place, work: impl FnOnce(&App) -> Result<T, Refusal> + Send + 'static) -> Result<T, Refusal> {
    let turn = tokio::time::timeout(PATIENCE, app.sign_in_turn.clone().lock_owned()).await.map_err(|_| Refusal::Throttled(PATIENCE))?;
    let app = app.clone();
    tokio::task::spawn_blocking(move || {
        let _held = (turn, place);
        work(&app)
    })
    .await?
}

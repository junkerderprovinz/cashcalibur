//! How much of the memory each person may take up at once. Whoever wants more
//! waits a while and is then told to come back.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::body::HttpBody;
use axum::extract::{Extension, Request, State};
use axum::http::{HeaderMap, header};
use axum::middleware::Next;
use axum::response::Response;
use tokio::sync::{Notify, OwnedMutexGuard};
use tokio::time::timeout;

use crate::app::App;
use crate::auth::Who;
use crate::error::{Error, Result};
use crate::flow::{Kept, Outgoing};
use crate::move_in;
use crate::serving::Seat;

/// How many people with everything they may have fit beside the owner.
const INVITED: usize = 2;

#[derive(Clone, Copy)]
pub struct Limits {
    /// The bodies a person is sending and the answers they have not read.
    pub bytes: usize,
    pub requests: usize,
    /// How long a request waits for the ones before it.
    pub patience: Duration,
    /// The database of a backup that is sent here. It stays in memory, and while
    /// there is no password anybody in the network can send one.
    pub uploaded: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { bytes: 64 << 20, requests: 96, patience: Duration::from_secs(20), uploaded: 256 << 20 }
    }
}

#[derive(Default)]
pub struct Load {
    pub limits: Limits,
    people: Mutex<HashMap<i64, Person>>,
    freed: Notify,
    /// Held while a file is unpacked.
    unpacking: Turn,
    /// Held by invited people as well, so that one of them at most is ahead of the owner.
    invited: Turn,
}

type Turn = Arc<tokio::sync::Mutex<()>>;

#[derive(Default)]
struct Person {
    owner: bool,
    held: Held,
    /// Held while one of their large answers is put together.
    turn: Turn,
    /// Held from unpacking a file until what was in it is put away.
    file: Turn,
}

#[derive(Default, Clone, Copy)]
struct Held {
    bytes: usize,
    requests: usize,
}

impl Load {
    pub fn new(limits: Limits) -> Load {
        Load { limits, ..Load::default() }
    }

    fn people(&self) -> MutexGuard<'_, HashMap<i64, Person>> {
        self.people.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether somebody may take up this much more. A single thing of theirs may
    /// be larger than their share, or they could never have it.
    fn fits(&self, people: &HashMap<i64, Person>, who: &Who, more: Held) -> bool {
        let within = |held: Held, times: usize| {
            (held.bytes == 0 || held.bytes + more.bytes.max(1) <= times * self.limits.bytes) && held.requests + more.requests <= times * self.limits.requests
        };
        let mine = people.get(&who.person).map(|p| p.held).unwrap_or_default();
        let invited = people
            .values()
            .filter(|p| !p.owner)
            .fold(Held::default(), |sum, p| Held { bytes: sum.bytes + p.held.bytes, requests: sum.requests + p.held.requests });
        within(mine, 1) && (who.owner || within(invited, INVITED))
    }

    async fn wait_for(&self, who: &Who, more: Held) -> Result {
        let room = async {
            loop {
                let freed = self.freed.notified();
                {
                    let mut people = self.people();
                    if self.fits(&people, who, more) {
                        let person = people.entry(who.person).or_default();
                        person.owner = who.owner;
                        person.held.bytes += more.bytes;
                        person.held.requests += more.requests;
                        return;
                    }
                }
                freed.await;
            }
        };
        timeout(self.limits.patience, room).await.map_err(|_| Error::Busy)
    }

    fn turn(&self, who: &Who) -> Turn {
        self.people().entry(who.person).or_default().turn.clone()
    }

    /// Unpacks a file, which may take far more memory than its share says, so only
    /// one is unpacked at a time. Whoever asked holds on to the guard while there
    /// is something left of it.
    pub async fn unpack<T: Send + 'static>(&self, who: &Who, work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<(T, OwnedMutexGuard<()>)> {
        let own = self.people().entry(who.person).or_default().file.clone();
        let turns = async {
            let own = own.lock_owned().await;
            let invited = if who.owner { None } else { Some(self.invited.clone().lock_owned().await) };
            (own, invited, self.unpacking.clone().lock_owned().await)
        };
        let (own, invited, unpacking) = timeout(self.limits.patience, turns).await.map_err(|_| Error::Busy)?;
        // It goes on when the caller hangs up, so the guards go along.
        tokio::task::spawn_blocking(move || {
            let found = work();
            drop((invited, unpacking));
            Ok((found?, own))
        })
        .await?
    }
}

/// What one request takes up.
struct Place {
    app: App,
    person: i64,
    bytes: usize,
}

impl Kept for Place {
    fn weigh(&mut self, bytes: usize) {
        if let Some(person) = self.app.load.people().get_mut(&self.person) {
            person.held.bytes = person.held.bytes - self.bytes + bytes;
        }
        self.bytes = bytes;
        self.app.load.freed.notify_waiters();
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if let Some(person) = self.app.load.people().get_mut(&self.person) {
            person.held.bytes -= self.bytes;
            person.held.requests -= 1;
        }
        self.app.load.freed.notify_waiters();
    }
}

/// Counts a request with its body to the share of whoever is signed in, and
/// then its answer until that has been read.
pub async fn hold(State(app): State<App>, Extension(who): Extension<Who>, request: Request, next: Next) -> Result<Response> {
    let bytes = length(request.headers());
    held(app, who, bytes, request, next).await
}

/// The same for a body that goes to the disk as it comes in.
pub async fn hold_stream(State(app): State<App>, Extension(who): Extension<Who>, request: Request, next: Next) -> Result<Response> {
    held(app, who, 0, request, next).await
}

async fn held(app: App, who: Who, bytes: usize, request: Request, next: Next) -> Result<Response> {
    app.load.wait_for(&who, Held { bytes, requests: 1 }).await?;
    let mut place = Place { app, person: who.person, bytes };
    if let Some(seat) = request.extensions().get::<Seat>() {
        seat.is_known();
    }
    let answer = next.run(request).await;
    place.weigh(answer.body().size_hint().exact().unwrap_or(0) as usize);
    Ok(answer.map(|body| Outgoing::body(body, place)))
}

/// What a body will come to. One that does not say so may be as long as any.
fn length(headers: &HeaderMap) -> usize {
    match headers.get(header::CONTENT_LENGTH).map(|length| length.to_str().ok().and_then(|l| l.parse().ok())) {
        Some(length) => length.unwrap_or(move_in::LARGEST).min(move_in::LARGEST),
        None if headers.contains_key(header::TRANSFER_ENCODING) => move_in::LARGEST,
        None => 0,
    }
}

/// Puts the large answers for a person together one at a time, each once the
/// ones before have left room for it.
pub async fn in_turn(State(app): State<App>, Extension(who): Extension<Who>, request: Request, next: Next) -> Result<Response> {
    let turn = app.load.turn(&who);
    let _turn = timeout(app.load.limits.patience, turn.lock()).await.map_err(|_| Error::Busy)?;
    app.load.wait_for(&who, Held::default()).await?;
    Ok(next.run(request).await)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::StatusCode;
    use jiff::civil::date;
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn one_file_is_unpacked_at_a_time_even_if_nobody_waits_for_it() {
        let app = App::in_memory(|| date(2026, 12, 22)).unwrap().holding(Limits { patience: Duration::from_millis(100), ..Limits::default() });
        app.db().execute("INSERT INTO person (id, name) VALUES (2, 'Kim')", []).unwrap();
        let kim = Who::of(&app.db(), 2).unwrap();
        let (finish, finished) = std::sync::mpsc::channel::<()>();
        let unpacking = app.load.unpack(&kim, move || Ok(finished.recv().is_err()));
        assert!(timeout(Duration::from_millis(50), unpacking).await.is_err());

        let table = "Datum;Name;Betrag\n21.12.2026;Kino;-12,00\n";
        let form = format!("--cut\r\ncontent-disposition: form-data; name=\"file\"; filename=\"x\"\r\n\r\n{table}\r\n--cut--\r\n");
        let send = |path: &str| {
            let request = Request::post(format!("/api{path}")).header("content-type", "multipart/form-data; boundary=cut");
            let body = if path.starts_with("/move-in") { form.clone() } else { table.to_owned() };
            let router = app.clone().router();
            let request = request.body(Body::from(body)).unwrap();
            async move { router.oneshot(request).await.unwrap().status() }
        };
        for path in ["/import/look", "/import?name=Neu", "/move-in/look?from=ynab", "/move-in?from=ynab"] {
            assert_eq!(send(path).await, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        }
        drop(finish);
        assert_eq!(send("/import/look").await, StatusCode::OK);
    }

    #[tokio::test]
    async fn somebody_with_the_rest_of_a_file_only_holds_up_their_own_next_one() {
        let app = App::in_memory(|| date(2026, 12, 22)).unwrap().holding(Limits { patience: Duration::from_millis(50), ..Limits::default() });
        app.db().execute("INSERT INTO person (id, name) VALUES (2, 'Kim'), (3, 'Mara')", []).unwrap();
        let [kim, mara] = [2, 3].map(|id| Who::of(&app.db(), id).unwrap());
        let _rest = app.load.unpack(&kim, || Ok(())).await.unwrap();
        assert!(matches!(app.load.unpack(&kim, || Ok(())).await, Err(Error::Busy)));
        for who in [&mara, &Who::owner()] {
            assert!(app.load.unpack(who, || Ok(())).await.is_ok());
        }
    }
}

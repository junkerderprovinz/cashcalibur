use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::{Context, bail};
use axum::extract::DefaultBodyLimit;
use axum::http::{Extensions, HeaderMap, StatusCode, Version};
use axum::routing::{get, post};
use axum::{Router, middleware};
use ipnet::IpNet;
use jiff::civil::Date;
use rusqlite::Connection;
use tokio::sync::{broadcast, watch};
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{DefaultPredicate, Predicate};

use crate::auth::{self, Who};
use crate::disk::{Filler, Space};
use crate::error::{Error, Result};
use crate::keybox::{self, Keybox};
use crate::load::{self, Load};
use crate::outside::Outside;
use crate::patience::Late;
use crate::secrets::Vault;
use crate::sorting::SHOPS;
use crate::{
    about, backups, commands, db, export, import, intake, ki, move_in, patience, people, pot, push, receipts, renewal, settings, state, tax, undo, ways, web,
};

pub const DATABASE: &str = "cashcalibur.db";
pub const KEY_FILE: &str = "key";

#[derive(Clone)]
pub struct App(Arc<Inner>);

pub struct Inner {
    db: Mutex<Connection>,
    today: fn() -> Date,
    pub keybox: Arc<Keybox>,
    pub vault: Vault,
    /// Where receipts and backups lie. None keeps everything in memory.
    pub dir: Option<PathBuf>,
    pub outside: Outside,
    pub hosts: Vec<String>,
    pub proxies: Vec<IpNet>,
    pub door: auth::Door,
    pub load: Load,
    /// What stands in for the disk in a test.
    disk: Option<Box<dyn Fn() -> Space + Send + Sync>>,
    /// Password checks run one at a time, so guessing in parallel gains nothing.
    pub sign_in_turn: Arc<tokio::sync::Mutex<()>>,
    pub fints: ways::fints::Desk,
    pub claimed: ways::simplefin::Claimed,
    pub fetches: ways::Fetches,
    pub asked: ki::Asked,
    pub folders: tax::Folders,
    /// Held while files in the data folder are written, copied or cleared away.
    pub files: tokio::sync::Mutex<()>,
    changed: broadcast::Sender<i64>,
    sessions: watch::Sender<()>,
    /// The last field, so that it tells of the end when the database is closed.
    closing: watch::Sender<bool>,
}

/// Follows an app to its end without holding on to it.
#[derive(Clone)]
pub struct Closing(watch::Receiver<bool>);

impl Closing {
    /// Waits until the app is to close. False if it went without being told to.
    pub async fn begun(&mut self) -> bool {
        self.0.wait_for(|closing| *closing).await.is_ok()
    }

    pub fn has_begun(&self) -> bool {
        *self.0.borrow()
    }

    /// Waits until nothing uses the app any more.
    pub async fn over(&mut self) {
        while self.0.changed().await.is_ok() {}
    }
}

impl std::ops::Deref for App {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl App {
    pub fn open(dir: &Path, today: fn() -> Date) -> anyhow::Result<App> {
        App::unlocked(dir, Arc::new(App::keybox(dir)?), today)
    }

    /// The key of a data folder. A new one beside a database from before would
    /// only hide that the right one is missing.
    pub fn keybox(dir: &Path) -> anyhow::Result<Keybox> {
        let key = dir.join(KEY_FILE);
        if dir.join(DATABASE).exists() && !key.exists() {
            bail!("{} is missing. Put it back, or restore a backup into an empty folder", key.display());
        }
        Keybox::open(&key)
    }

    /// Opens a data folder with its key.
    pub fn unlocked(dir: &Path, keybox: Arc<Keybox>, today: fn() -> Date) -> anyhow::Result<App> {
        backups::sweep(dir)?;
        renewal::settle(dir, &keybox)?;
        let db = db::open(&dir.join(DATABASE), &keybox.key(keybox::DATABASE).context("the key is locked")?)?;
        if let Err(e) = keybox::follow(&keybox, &db) {
            tracing::error!("take old passwords off the key: {e:?}");
        }
        App::with(db, keybox, Some(dir.to_owned()), today)
    }

    pub fn in_memory(today: fn() -> Date) -> anyhow::Result<App> {
        App::with(db::in_memory()?, Arc::new(Keybox::in_memory()), None, today)
    }

    fn with(mut db: Connection, keybox: Arc<Keybox>, dir: Option<PathBuf>, today: fn() -> Date) -> anyhow::Result<App> {
        if let Err(e) = sort_again(&mut db) {
            tracing::error!("sort the bookings without a category: {e:?}");
        }
        let vault = Vault::with(keybox.key(keybox::VAULT).context("the key is locked")?).or(keybox.older(keybox::VAULT));
        Ok(App(Arc::new(Inner {
            db: Mutex::new(db),
            today,
            keybox,
            vault,
            dir,
            outside: Outside::default(),
            hosts: vec![],
            proxies: vec![],
            door: auth::Door::default(),
            load: Load::default(),
            disk: None,
            sign_in_turn: Arc::default(),
            fints: ways::fints::Desk::default(),
            claimed: ways::simplefin::Claimed::default(),
            fetches: ways::Fetches::default(),
            asked: ki::Asked::default(),
            folders: tax::Folders::default(),
            files: tokio::sync::Mutex::new(()),
            changed: broadcast::channel(16).0,
            sessions: watch::Sender::default(),
            closing: watch::Sender::default(),
        })))
    }

    /// Sends every request that would go to an outside service to `url`, for
    /// tests and demos.
    pub fn instead(mut self, url: &str) -> App {
        if let Some(inner) = Arc::get_mut(&mut self.0) {
            inner.outside = Outside::instead(url);
        }
        self
    }

    /// Limits for tests, which are far smaller than the usual ones.
    pub fn holding(mut self, limits: load::Limits) -> App {
        if let Some(inner) = Arc::get_mut(&mut self.0) {
            inner.load = Load::new(limits);
        }
        self
    }

    /// Takes the word of `space` for how full the disk is, for tests.
    pub fn on_a_disk(mut self, space: impl Fn() -> Space + Send + Sync + 'static) -> App {
        if let Some(inner) = Arc::get_mut(&mut self.0) {
            inner.disk = Some(Box::new(space));
        }
        self
    }

    /// Names besides those of the home network under which the app is open while
    /// it has no password, separated by commas.
    pub fn answering_to(mut self, hosts: &str) -> App {
        if let Some(inner) = Arc::get_mut(&mut self.0) {
            inner.hosts = hosts.split(',').map(|h| h.trim().to_lowercase()).filter(|h| !h.is_empty()).collect();
        }
        self
    }

    /// Proxies in front of the app, separated by commas, whose word on where a
    /// request comes from counts.
    pub fn behind(mut self, proxies: &str) -> anyhow::Result<App> {
        let proxies = auth::proxies(proxies)?;
        if let Some(inner) = Arc::get_mut(&mut self.0) {
            inner.proxies = proxies;
        }
        Ok(self)
    }

    pub fn today(&self) -> Date {
        (self.today)()
    }

    /// A folder beside the database, made when it is first needed.
    pub fn folder(&self, name: &str) -> Result<PathBuf> {
        let folder = self.dir.as_ref().ok_or(Error::Invalid("no_data_folder"))?.join(name);
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    /// How full the disk of a folder is, where that can be told.
    pub fn space(&self, folder: &Path) -> Option<Space> {
        self.disk.as_ref().map_or_else(|| Space::of(folder), |disk| Some(disk()))
    }

    /// The database for work that belongs to no person, such as signing in.
    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The database with `visible` holding just the accounts this person sees.
    pub fn read(&self, who: &Who) -> Result<MutexGuard<'_, Connection>> {
        let db = self.db();
        scope(&db, who)?;
        Ok(db)
    }

    /// Runs a change completely or not at all and tells the other devices.
    pub fn write<T>(&self, who: &Who, change: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut db = self.db();
        scope(&db, who)?;
        let tx = db.transaction()?;
        let rev: i64 = tx.query_row("UPDATE clock SET rev = rev + 1 RETURNING rev", [], |r| r.get(0))?;
        let before = size(&tx)?;
        let out = change(&tx)?;
        pot::share_debits(&tx, self.today())?;
        undo::finish(&tx)?;
        if let Some(space) = self.dir.as_ref().and_then(|dir| self.space(dir)) {
            space.must_grow(size(&tx)?.saturating_sub(before), Filler::of(who))?;
        }
        tx.commit()?;
        self.announce(rev);
        Ok(out)
    }

    /// Tells the other devices about a revision that was written past `write`.
    pub fn announce(&self, rev: i64) {
        // Nobody listening is fine.
        let _ = self.changed.send(rev);
    }

    pub fn changes(&self) -> broadcast::Receiver<i64> {
        self.changed.subscribe()
    }

    /// Lets every open page find out whether its session still counts. Whoever
    /// ends one calls this before letting go of the database, or after.
    pub fn sessions_ended(&self) {
        self.sessions.send_replace(());
    }

    /// Has everything let go of the app, which starts again once it is gone.
    pub fn close(&self) {
        self.closing.send_replace(true);
    }

    pub fn closing(&self) -> Closing {
        Closing(self.closing.subscribe())
    }

    pub fn endings(&self) -> watch::Receiver<()> {
        self.sessions.subscribe()
    }

    pub fn router(self) -> Router {
        let turn = middleware::from_fn_with_state(self.clone(), load::in_turn);
        let open = Router::new()
            .route("/session", get(auth::status))
            .route("/invitation", post(auth::accept))
            .route("/invitation/look", post(auth::look))
            .route("/enable/return", get(ways::enable::back))
            .layer(DefaultBodyLimit::max(auth::LARGEST));
        let restore = Router::new()
            .route("/backups/restore", post(backups::restore_upload).layer(DefaultBodyLimit::disable()))
            .route_layer(middleware::from_fn_with_state(self.clone(), load::hold_stream));
        let closed = Router::new()
            .route("/state", get(state::read).layer(turn.clone()))
            .route("/events", get(state::events))
            .route("/do", post(commands::run))
            .route("/banks", post(ways::connect).layer(middleware::from_fn(patience::keep)))
            .route("/banks/{name}/fetch", post(ways::fetch_now).layer(middleware::from_fn(patience::keep)))
            .route("/fints", get(ways::fints::about).put(ways::fints::product).post(ways::fints::start))
            .route("/fints/{id}", post(ways::fints::answer).delete(ways::fints::stop))
            .route("/enable", get(ways::enable::look).put(ways::enable::set_up).delete(ways::enable::forget))
            .route("/enable/banks", get(ways::enable::banks))
            .route("/enable/start", post(ways::enable::start))
            .route("/enable/confirm", post(ways::enable::confirm))
            .route("/import/look", post(import::look).layer(DefaultBodyLimit::max(import::LARGEST)))
            .route("/import", post(import::take).layer(DefaultBodyLimit::max(import::LARGEST)))
            .route(
                "/bookings/{id}/receipt",
                get(receipts::show).layer(turn.clone()).put(receipts::put).delete(receipts::remove).layer(DefaultBodyLimit::max(receipts::LARGEST)),
            )
            .route("/people/{id}/photo", get(people::photo))
            .route("/push", get(push::key).put(push::subscribe).delete(push::unsubscribe))
            .route("/news", get(push::news).layer(turn.clone()))
            .route("/move-in/look", post(move_in::look).layer(DefaultBodyLimit::max(move_in::LARGEST)))
            .route("/move-in", post(move_in::take).layer(DefaultBodyLimit::max(move_in::LARGEST)))
            .route("/backup", post(backups::fresh))
            .route("/backups", get(backups::list).post(backups::keep))
            .route("/backups/{name}", get(backups::fetch).delete(backups::remove))
            .route("/backups/{name}/restore", post(backups::restore_kept))
            .route("/encryption", get(keybox::look))
            .route("/encryption/codes", post(keybox::renew_codes))
            .route("/encryption/renew", post(renewal::renew).layer(middleware::from_fn(patience::keep)))
            .route("/version", get(about::version).post(about::look))
            .route("/report", get(about::report))
            .route("/export.csv", get(export::table).layer(turn))
            .route("/tax.zip", get(tax::folder))
            .nest("/ki", ki::routes())
            .route_layer(middleware::from_fn_with_state(self.clone(), load::hold))
            .merge(restore)
            .route_layer(middleware::from_fn_with_state(self.clone(), auth::require));
        let gone = || async { Error::NotFound };
        let ready = |_: StatusCode, _: Version, _: &HeaderMap, about: &Extensions| about.get::<Late>().is_none();
        Router::new()
            .nest("/api", open.merge(closed).nest("/signin/v1", auth::routes(&self)).fallback(gone))
            .route("/health", get(|| async { "ok" }))
            .fallback(web::serve)
            .layer(middleware::from_fn(auth::same_site))
            .layer(CompressionLayer::new().no_br().compress_when(DefaultPredicate::new().and(ready)))
            .with_state(self)
    }
}

/// How large the file of the database is, or will be once a change is through.
fn size(db: &Connection) -> Result<u64> {
    // An encrypted database tells its page size as text, which only the product turns into a number.
    let bytes: i64 = db.query_row("SELECT page_count * page_size FROM pragma_page_count, pragma_page_size", [], |r| r.get(0))?;
    Ok(bytes as u64)
}

pub fn scope(db: &Connection, who: &Who) -> Result {
    who.must_still_be_in(db)?;
    see_as(db, who.person)
}

fn see_as(db: &Connection, person: i64) -> Result {
    db.execute_batch("DELETE FROM temp.me; DELETE FROM temp.withheld;")?;
    db.execute("INSERT INTO temp.me VALUES (?)", [person])?;
    show_accounts(db)
}

/// Does a part of a change with what somebody else sees and nothing more.
pub fn as_person(db: &Connection, person: i64, part: impl FnOnce() -> Result) -> Result {
    let me = db.query_row("SELECT person_id FROM temp.me", [], |r| r.get(0))?;
    see_as(db, person)?;
    part()?;
    see_as(db, me)
}

/// Fills `visible` again, for a change that adds an account or shares one.
pub fn show_accounts(db: &Connection) -> Result {
    db.execute("DELETE FROM temp.visible", [])?;
    db.execute("INSERT INTO temp.visible SELECT account_id FROM temp.reach WHERE person_id = (SELECT person_id FROM temp.me)", [])?;
    Ok(())
}

/// Gives bookings without a category another chance after an update that knows
/// more shops.
fn sort_again(db: &mut Connection) -> Result {
    const DONE: &str = "sorted";
    if settings::read::<i64>(db, DONE)? == Some(SHOPS) {
        return Ok(());
    }
    let tx = db.transaction()?;
    tx.execute("UPDATE clock SET rev = rev + 1", [])?;
    see_as(&tx, tx.query_row("SELECT id FROM person WHERE owner", [], |r| r.get(0))?)?;
    intake::sort(&tx)?;
    settings::write(&tx, DONE, &SHOPS)?;
    Ok(tx.commit()?)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn category(db: &Connection) -> Option<i64> {
        db.query_row("SELECT category_id FROM booking", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn bookings_left_over_are_sorted_once_when_more_shops_are_known() {
        let db = db::in_memory().unwrap();
        db.execute_batch(
            "INSERT INTO category (id, name, art) VALUES (5, 'Lebensmittel', 'lebensmittel');
             INSERT INTO account (id, holder, name) VALUES (1, 1, 'Giro');
             INSERT INTO booking (account_id, day, name, payee_key, purpose, amount, nameless) VALUES (1, '2026-12-01', 'Karte', 'karte', 'REWE 4711', -1000, 1);",
        )
        .unwrap();
        let app = App::with(db, Arc::new(Keybox::in_memory()), None, || date(2026, 12, 22)).unwrap();
        assert_eq!(category(&app.db()), Some(5));

        app.db().execute("UPDATE booking SET category_id = NULL", []).unwrap();
        sort_again(&mut app.db()).unwrap();
        assert_eq!(category(&app.db()), None);
    }
}

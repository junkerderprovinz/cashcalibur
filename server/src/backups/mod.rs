//! Backups of everything in one file, by hand and by the clock.

mod file;
mod pack;
mod restore;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use axum::Json;
use axum::body::Body;
use axum::extract::{Extension, Multipart, Path as Named, State};
use axum::http::header;
use axum::response::{AppendHeaders, IntoResponse, Response};
use futures_util::TryStreamExt;
use jiff::civil::{DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tempfile::{NamedTempFile, TempDir};
use tokio::io::AsyncWriteExt;
use tokio_util::io::{ReaderStream, StreamReader};

use crate::app::App;
use crate::auth::{self, Caller, Refusal, Who};
use crate::disk::Filler;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::{people, push, secrets, settings as stored};
pub use file::Key;

/// The secret that seals backups the way the owner's password would.
pub const KEY: &str = "backup_key";
/// Secrets that belong to this server and stay out of every backup.
const OWN: [&str; 3] = [KEY, push::KEY, auth::RECOVERY_KEY];
const SETTINGS: &str = "backups";
const LAST: &str = "backups_last";
/// The receipts by name that could not be read for the last backup.
const LOST: &str = "backups_lost";
const OPEN: &str = "backups_open";
/// In a backup: the people who have a second factor, whether it goes along or not.
const GUARDED: &str = "backups_guarded";
const STAGING: &str = "staging-";
const NAME: &str = "cashcalibur-%Y-%m-%d-%H%M%S.backup";
/// How a backup is called while it is being written.
const UNFINISHED: &str = ".cashcalibur-";
/// By these files Docker and Podman tell what is a container.
#[cfg(unix)]
const CONTAINER: [&str; 2] = ["/.dockerenv", "/run/.containerenv"];

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    plan: Plan,
    /// Keys and bank access go along, which takes a password.
    carry: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Plan {
    on: bool,
    every_days: i32,
    at: String,
    keep: usize,
    /// Empty for the one in the data folder.
    folder: String,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan { on: true, every_days: 1, at: "03:00".into(), keep: 7, folder: String::new() }
    }
}

impl Plan {
    fn time(&self) -> Result<Time> {
        Time::strptime("%H:%M", &self.at).map_err(|_| Error::Invalid("backups_plan"))
    }

    /// The folder for the backups, which may not be there until the first one
    /// is written.
    fn folder(&self, app: &App) -> Result<PathBuf> {
        if self.folder.is_empty() {
            return app.folder(SETTINGS);
        }
        let folder = PathBuf::from(&self.folder);
        let there = folder.ancestors().find(|f| f.exists()).filter(|_| folder.is_absolute()).ok_or(Error::Invalid("folder_unusable"))?;
        if NamedTempFile::new_in(there).is_err() {
            return Err(Error::Invalid("folder_unusable"));
        }
        #[cfg(unix)]
        if let Some(data) = app.dir.as_ref().filter(|_| CONTAINER.iter().any(|mark| Path::new(mark).exists())) {
            use std::os::unix::fs::MetadataExt;
            let disk = |path: &Path| path.metadata().map(|m| m.dev());
            if goes_with_the_container(disk(Path::new("/"))?, disk(data)?, disk(there)?) {
                return Err(Error::Invalid("folder_unmapped"));
            }
        }
        Ok(folder)
    }
}

/// Whether a folder lies in the container itself, which the next update throws
/// away, while the data does not. Takes the disks the three are on.
#[cfg(any(unix, test))]
fn goes_with_the_container(root: u64, data: u64, folder: u64) -> bool {
    folder == root && data != root
}

/// How the last automatic backup went.
#[derive(Serialize, Deserialize)]
struct Last {
    at: DateTime,
    /// False until there was one, `at` is then when the waiting began.
    made: bool,
    rev: i64,
    trouble: Option<String>,
}

/// Where backups may lie that were made without a password.
#[derive(Serialize, Deserialize, Default)]
struct Open {
    /// As the plan names them.
    folders: BTreeSet<String>,
    /// The last try to seal them failed.
    failed: bool,
}

impl Open {
    fn read(db: &Connection) -> Result<Open> {
        Ok(match stored::read(db, OPEN)? {
            Some(open) => open,
            None => Open::default().with_those_in_use(db)?,
        })
    }

    fn with_those_in_use(mut self, db: &Connection) -> Result<Open> {
        self.folders.extend([String::new(), settings(db)?.plan.folder]);
        Ok(self)
    }
}

pub fn settings(db: &Connection) -> Result<Settings> {
    Ok(stored::read(db, SETTINGS)?.unwrap_or_default())
}

pub fn change(app: &App, db: &Connection, who: &Who, patch: Map<String, Value>) -> Result {
    who.must_own()?;
    let before = settings(db)?.plan.folder;
    people::merge(db, SETTINGS, patch)?;
    let new: Settings = stored::read(db, SETTINGS).map_err(|_| Error::Invalid("backups_plan"))?.unwrap_or_default();
    new.plan.time()?;
    if !(1..=365).contains(&new.plan.every_days) || !(1..=1000).contains(&new.plan.keep) {
        return Err(Error::Invalid("backups_plan"));
    }
    if !new.plan.folder.is_empty() {
        new.plan.folder(app)?;
    }
    if new.carry && !auth::password_set(db)? {
        return Err(Error::Invalid("password_first"));
    }
    if new.plan.folder != before && !auth::password_set(db)? {
        let mut open = Open::read(db)?;
        open.folders.insert(before);
        stored::write(db, OPEN, &open)?;
    }
    stored::write(db, SETTINGS, &new)
}

/// Follows the owner's password, of which only a hash is kept.
pub fn lock_with(app: &App, db: &Connection, key: Option<&Key>) -> Result {
    match key {
        Some(key) => {
            app.vault.write(db, KEY, key)?;
            look_again(db)
        }
        None => {
            secrets::forget(db, KEY)?;
            stored::write(db, SETTINGS, &Settings { carry: false, ..settings(db)? })
        }
    }
}

/// Has the folders in use searched for readable backups once more.
fn look_again(db: &Connection) -> Result {
    stored::write(db, OPEN, &Open::read(db)?.with_those_in_use(db)?)
}

/// Read while holding `App::files` for anything that is kept, so that `seal_kept`
/// comes after every backup written without a key.
fn key(app: &App) -> Result<Option<Key>> {
    app.vault.read(&app.db(), KEY)
}

/// Seals the backups from before there was a password, which would lie readable
/// beside everything it locks. The next round of chores makes up for a failure.
pub fn seal_kept(app: &App) {
    if let Err(e) = seal_folders(app) {
        tracing::error!("seal the backups from before the password: {}", e.code());
    }
}

fn seal_folders(app: &App) -> Result {
    let _files = app.files.blocking_lock();
    let Some(key) = key(app)?.filter(|_| app.dir.is_some()) else { return Ok(()) };
    let Open { folders, failed: before } = Open::read(&app.db())?;
    let (mut done, mut failed) = (vec![], false);
    for name in folders {
        let folder = if name.is_empty() { app.folder(SETTINGS) } else { Ok(PathBuf::from(&name)) };
        match folder.and_then(|folder| seal_open(&folder, &key)) {
            Ok(true) => done.push(name),
            // A share may be away for a while.
            Ok(false) => {}
            Err(e) => {
                tracing::error!("seal the backups in {}: {e:?}", if name.is_empty() { SETTINGS } else { &name });
                failed = true;
            }
        }
    }
    if done.is_empty() && failed == before {
        return Ok(());
    }
    let db = app.db();
    let mut open = Open::read(&db)?;
    open.folders.retain(|name| !done.contains(name));
    stored::write(&db, OPEN, &Open { failed, ..open })
}

/// Seals what lies readable in a folder, and as much of it as possible where
/// something fails. False if the folder is not there.
fn seal_open(folder: &Path, key: &Key) -> Result<bool> {
    if !folder.exists() {
        return Ok(false);
    }
    clear_unfinished(folder)?;
    let mut done = Ok(true);
    for name in names(folder)? {
        if let Err(e) = seal_one(folder, &name, key) {
            done = Err(e);
        }
    }
    done
}

fn seal_one(folder: &Path, name: &str, key: &Key) -> Result {
    let path = folder.join(name);
    let mut open = File::open(&path)?;
    if !file::head(&mut BufReader::new(&open)).is_ok_and(|(head, _)| head.lock.is_none()) {
        return Ok(());
    }
    open.rewind()?;
    let mut sealed = unfinished(folder)?;
    file::seal(BufReader::new(open), sealed.as_file_mut(), key)?;
    sealed.as_file().sync_all()?;
    sealed.persist(path)?;
    Ok(())
}

/// Makes a backup that has proved to open, and seals those once more that still
/// open with the old password.
pub fn secure(app: &App, old: &str) -> Result {
    let _files = app.files.blocking_lock();
    let key = key(app)?.ok_or(Error::Invalid("password_first"))?;
    let name = restore::keep_first(app, Some(&key))?;
    let folder = settings(&app.db())?.plan.folder(app)?;
    restore::prove(app, File::open(folder.join(name))?)?;
    let mut opener = None;
    for name in names(&folder)? {
        if let Err(e) = seal_anew(app, &folder, &name, old, &mut opener, &key) {
            tracing::error!("seal {name} with the new password: {e:?}");
        }
    }
    Ok(())
}

/// Keeps what opens the backup for the next one, since most have it in common.
fn seal_anew(app: &App, folder: &Path, name: &str, old: &str, opener: &mut Option<Key>, key: &Key) -> Result {
    let path = folder.join(name);
    let mut file = BufReader::new(File::open(&path)?);
    let (head, start) = file::head(&mut file)?;
    let Some(lock) = head.lock.as_ref().filter(|lock| !key.fits(lock)) else { return Ok(()) };
    let opener = match opener.take().filter(|known| known.fits(lock)) {
        Some(known) => opener.insert(known),
        None => opener.insert(Key::of(old, lock)?),
    };
    let body = match file::body(file, Some((lock, opener)), start) {
        Err(Error::Invalid("wrong_password")) => return Ok(()),
        body => body?,
    };
    if let Some(space) = app.space(folder) {
        space.must_take(path.metadata()?.len(), Filler::Backup)?;
    }
    let mut sealed = unfinished(folder)?;
    file::pack(head, body, sealed.as_file_mut(), key)?;
    sealed.as_file().sync_all()?;
    sealed.persist(path)?;
    Ok(())
}

/// Throws away what an interrupted backup or restore has left.
pub fn sweep(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(STAGING) {
            std::fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

/// A folder for work in progress, on the same disk as the data.
fn staging(app: &App) -> Result<TempDir> {
    let dir = app.dir.as_ref().ok_or(Error::Invalid("no_data_folder"))?;
    Ok(TempDir::with_prefix_in(STAGING, dir)?)
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work).await?
}

/// Makes a backup and sends it without keeping it.
pub async fn fresh(State(app): State<App>, Extension(who): Extension<Who>) -> Result<Response> {
    who.must_own()?;
    let file = blocking(move || {
        let made = Timestamp::now();
        let mut file = tempfile::tempfile_in(app.dir.as_ref().ok_or(Error::Invalid("no_data_folder"))?)?;
        let _files = app.files.blocking_lock();
        let key = key(&app)?;
        pack::write(&app, &mut file, made, key.as_ref())?;
        file.seek(SeekFrom::Start(0))?;
        Ok((name(made.to_zoned_datetime(TimeZone::system()).datetime()), file))
    });
    let (name, file) = file.await?;
    download(&name, file)
}

fn name(at: DateTime) -> String {
    at.strftime(NAME).to_string()
}

fn download(name: &str, file: File) -> Result<Response> {
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (header::CONTENT_LENGTH, file.metadata()?.len().to_string()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
        // Keeps the answer from being compressed a second time.
        (header::CONTENT_ENCODING, "identity".to_owned()),
    ];
    Ok((AppendHeaders(headers), Body::from_stream(ReaderStream::new(tokio::fs::File::from_std(file)))).into_response())
}

#[derive(Serialize)]
struct Kept {
    name: String,
    at: Timestamp,
    size: u64,
    sealed: bool,
    #[serde(skip)]
    lock: Option<file::Lock>,
    access: bool,
}

/// What is called like a backup in a folder. Anything else in it is left alone.
fn names(folder: &Path) -> Result<Vec<String>> {
    let mut list = vec![];
    for entry in std::fs::read_dir(folder)? {
        let Ok(name) = entry?.file_name().into_string() else { continue };
        if DateTime::strptime(NAME, &name).is_ok() {
            list.push(name);
        }
    }
    Ok(list)
}

/// The backups in a folder, newest first.
fn kept(folder: &Path) -> Result<Vec<Kept>> {
    let mut list = vec![];
    if !folder.exists() {
        return Ok(list);
    }
    for name in names(folder)? {
        let file = File::open(folder.join(&name))?;
        if let Ok((head, _)) = file::head(&mut BufReader::new(&file)) {
            list.push(Kept { name, at: head.made, size: file.metadata()?.len(), sealed: head.lock.is_some(), lock: head.lock, access: head.access });
        }
    }
    list.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(list)
}

pub async fn list(State(app): State<App>, Extension(who): Extension<Who>) -> Result<Json<Value>> {
    who.must_own()?;
    let (settings, last, lost, sealed, open) = {
        let db = app.db();
        (settings(&db)?, stored::read::<Last>(&db, LAST)?, lost(&db)?, auth::password_set(&db)?, Open::read(&db)?)
    };
    let folder = settings.plan.folder(&app);
    let trouble = folder.as_ref().err().map(|e| e.code().to_owned()).or(last.and_then(|l| l.trouble));
    let trouble = trouble.or((sealed && open.failed).then(|| "backups_unsealed".to_owned()));
    let list = folder.map_or(Ok(vec![]), |f| kept(&f))?;
    Ok(Json(json!({ "plan": settings.plan, "carry": settings.carry, "sealed": sealed, "trouble": trouble, "lost": lost, "list": list })))
}

/// The bookings that still name a receipt no backup could take along.
fn lost(db: &Connection) -> Result<Vec<Id>> {
    let mut read = db.prepare("SELECT id FROM booking WHERE receipt IN (SELECT value FROM json_each((SELECT value FROM setting WHERE key = ?)))")?;
    Ok(read.query_map([LOST], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

/// Finds a backup by a name from the list, so that no other file can be meant.
fn find(app: &App, name: &str) -> Result<PathBuf> {
    let folder = settings(&app.db())?.plan.folder(app)?;
    let known = kept(&folder)?.into_iter().find(|k| k.name == name).ok_or(Error::NotFound)?;
    Ok(folder.join(known.name))
}

pub async fn fetch(State(app): State<App>, Extension(who): Extension<Who>, Named(name): Named<String>) -> Result<Response> {
    who.must_own()?;
    download(&name, File::open(find(&app, &name)?)?)
}

pub async fn remove(State(app): State<App>, Extension(who): Extension<Who>, Named(name): Named<String>) -> Result<Json<Value>> {
    who.must_own()?;
    std::fs::remove_file(find(&app, &name)?)?;
    Ok(Json(json!({})))
}

pub async fn keep(State(app): State<App>, Extension(who): Extension<Who>) -> Result<Json<Value>> {
    who.must_own()?;
    let kept = blocking(move || {
        let _files = app.files.blocking_lock();
        let (name, _) = store(&app, ZonedDateTime::now().datetime(), key(&app)?.as_ref())?;
        let_go(&app)?;
        Ok(name)
    });
    let name = kept.await?;
    Ok(Json(json!({ "name": name })))
}

/// Deletes what a crash has left of a backup. The caller holds `App::files`, so
/// none is being written.
fn clear_unfinished(folder: &Path) -> std::io::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(UNFINISHED) && entry.file_type()?.is_file() {
            std::fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

fn unfinished(folder: &Path) -> std::io::Result<NamedTempFile> {
    let mut new = tempfile::Builder::new();
    new.prefix(UNFINISHED);
    // Left to the umask like any other file, so that a share can hand it out.
    #[cfg(unix)]
    new.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    new.tempfile_in(folder)
}

/// Puts a backup into the folder. Returns its name and the revision it holds. The
/// caller holds `App::files`.
fn store(app: &App, now: DateTime, key: Option<&Key>) -> Result<(String, i64)> {
    let folder = settings(&app.db())?.plan.folder(app)?;
    std::fs::create_dir_all(&folder).map_err(|_| Error::Invalid("folder_unusable"))?;
    clear_unfinished(&folder)?;
    if let Some(space) = app.space(&folder) {
        space.must_take(kept(&folder)?.first().map_or(0, |last| last.size), Filler::Backup)?;
    }
    let mut file = unfinished(&folder)?;
    let rev = pack::write(app, file.as_file_mut(), Timestamp::now(), key)?;
    if let Some(space) = app.space(&folder) {
        space.must_take(0, Filler::Backup)?;
    }
    let mut at = now;
    while folder.join(name(at)).exists() {
        at = at.checked_add(1.second())?;
    }
    file.as_file().sync_all()?;
    file.persist(folder.join(name(at)))?;
    Ok((name(at), rev))
}

/// Deletes the oldest backups, down to as many as the plan keeps.
fn let_go(app: &App) -> Result {
    let plan = settings(&app.db())?.plan;
    let folder = plan.folder(app)?;
    for old in kept(&folder)?.into_iter().skip(plan.keep) {
        std::fs::remove_file(folder.join(old.name))?;
    }
    Ok(())
}

/// Whether the newest backup opens with the password of today.
fn opens(folder: &Path, key: Option<&Key>) -> Result<bool> {
    Ok(kept(folder)?.first().is_some_and(|newest| match (&newest.lock, key) {
        (Some(lock), Some(key)) => key.fits(lock),
        (lock, key) => lock.is_none() && key.is_none(),
    }))
}

/// Makes the backup that is due by the plan, unless nothing has changed. Backups
/// that still have to be sealed do not wait for the plan.
pub async fn back_up(app: &App, now: DateTime) -> Result {
    let app = app.clone();
    if app.dir.is_none() {
        return Ok(());
    }
    blocking(move || {
        seal_kept(&app);
        let (plan, last, rev) = {
            let db = app.db();
            (settings(&db)?.plan, stored::read::<Last>(&db, LAST)?, db.query_row("SELECT rev FROM clock", [], |r| r.get::<_, i64>(0))?)
        };
        if !plan.on {
            return Ok(());
        }
        let Some(last) = last else { return stored::write(&app.db(), LAST, &Last { at: now, made: false, rev: 0, trouble: None }) };
        let at = plan.time()?;
        let due = match last.at.date().to_datetime(at) {
            _ if last.made => last.at.date().checked_add(plan.every_days.days())?.to_datetime(at),
            today if today > last.at => today,
            passed => passed.checked_add(1.day())?,
        };
        if now < due {
            return Ok(());
        }
        // Somebody may have put an older one back into the folder.
        look_again(&app.db())?;
        seal_kept(&app);
        let _files = app.files.blocking_lock();
        let key = key(&app)?;
        let fresh = if last.rev == rev && opens(&plan.folder(&app)?, key.as_ref())? {
            Ok(rev)
        } else {
            store(&app, now, key.as_ref()).and_then(|(_, rev)| let_go(&app).map(|()| rev))
        };
        let next = match &fresh {
            Ok(rev) => Last { at: now, made: true, rev: *rev, trouble: None },
            Err(e) => Last { trouble: Some(e.code().to_owned()), ..last },
        };
        stored::write(&app.db(), LAST, &next)?;
        fresh.map(|_| ())
    })
    .await
}

#[derive(Deserialize)]
pub struct Password {
    password: Option<String>,
}

pub async fn restore_kept(
    State(app): State<App>,
    Extension(who): Extension<Who>,
    Named(name): Named<String>,
    caller: Caller,
    Json(given): Json<Password>,
) -> Result<Response, Refusal> {
    who.must_own()?;
    auth::must_be_fresh(&app, &caller)?;
    let file = File::open(find(&app, &name)?)?;
    // Whoever can put a file there has the server anyway, so it may be as large as
    // a backup gets.
    restore::run(app, file, given.password, caller, u64::MAX).await
}

/// Takes a form with the password, if there is one, before the file.
pub async fn restore_upload(State(app): State<App>, Extension(who): Extension<Who>, caller: Caller, mut form: Multipart) -> Result<Response, Refusal> {
    who.must_own()?;
    // A large backup takes longer to arrive than a sign-in stays fresh. A browser
    // takes an answer before the end of it for a broken connection.
    let fresh = auth::must_be_fresh(&app, &caller);
    let mut password = None;
    let broken = |_| Error::Invalid("form_unclear");
    while let Some(field) = form.next_field().await.map_err(broken)? {
        match field.name() {
            Some("password") => password = Some(field.text().await.map_err(broken)?),
            Some("file") => {
                let file = tempfile::tempfile_in(app.dir.as_ref().ok_or(Error::Invalid("no_data_folder"))?)?;
                let mut out = tokio::fs::File::from_std(file);
                tokio::io::copy(&mut StreamReader::new(field.map_err(std::io::Error::other)), &mut out).await?;
                out.flush().await?;
                let mut file = out.into_std().await;
                file.seek(SeekFrom::Start(0))?;
                fresh?;
                let most = app.load.limits.uploaded;
                return restore::run(app, file, password, caller, most).await;
            }
            _ => {}
        }
    }
    Err(Error::Invalid("form_unclear").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_has_to_be_on_a_volume_where_the_data_is() {
        let (container, config, share) = (1, 2, 3);
        assert!(goes_with_the_container(container, config, container));
        assert!(!goes_with_the_container(container, config, config));
        assert!(!goes_with_the_container(container, config, share));
        assert!(!goes_with_the_container(container, container, container));
    }
}

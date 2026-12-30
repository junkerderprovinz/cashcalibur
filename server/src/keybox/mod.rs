//! The key to everything in the data folder, in a file beside it that a copy of
//! the folder alone does not open.
//!
//! The same machine opens the file by itself, so work by the clock goes on after
//! a restart. On another machine it takes the owner's password or a recovery
//! code, which seals the key to the new machine. Until there is a password the
//! key stays readable, and so it does where nothing tells the machine from the
//! disk with the data.
//!
//! The same codes stand in for the owner's phone and for a forgotten password.

mod machine;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use anyhow::{Context, bail};
use aws_lc_rs::hmac;
use axum::Json;
use axum::extract::{Extension, State as Shared};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use jiff::Timestamp;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::Builder;

use crate::app::App;
use crate::auth::{self, Caller, Refusal, Who};
use crate::disk::sync_folder;
use crate::error::{Error, Result};
use crate::secrets::{Stretch, Vault, random};
pub use machine::Ids;

type Key = [u8; 32];

/// What a key is for.
pub const DATABASE: &str = "database";
pub const VAULT: &str = "vault";

const VERSION: u32 = 2;
const OWNER: i64 = 1;
const CODES: usize = 5;
const CODE_LENGTH: usize = 20;
/// Without the letters and digits that look alike.
const CODE_SIGNS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
/// How the file is called while it is being written.
const UNFINISHED: &str = ".key-";

pub struct Keybox {
    /// None keeps the key in memory.
    path: Option<PathBuf>,
    machine: Ids,
    /// Whether the machine seal in the file has opened here.
    held: bool,
    inner: Mutex<Inner>,
}

struct Inner {
    /// None while nothing has opened the file.
    key: Option<Key>,
    /// The one that is to take over, where there is one and it is open.
    next: Option<Key>,
    file: File,
}

#[derive(Debug, PartialEq)]
pub struct State {
    pub locked: bool,
    /// The key lies in the file as it is.
    pub readable: bool,
    /// The owner's password opens the key on another machine.
    pub recoverable: bool,
    pub codes: usize,
}

#[derive(Clone, Serialize, Deserialize)]
struct File {
    version: u32,
    /// The key itself while it is not sealed.
    key: Option<Key>,
    machine: Option<Seal>,
    /// Tells whether `machine` still fits the parts of this machine. The key
    /// goes into it, so it gives nothing away.
    sealed_to: Option<Key>,
    /// The owner's, and two of them while a new one is on its way. Older files
    /// have those of invited people too.
    passwords: BTreeMap<i64, Vec<Seal>>,
    codes: Option<Codes>,
    /// Tells a damaged key from the right one.
    check: Key,
    /// What this file becomes once the database is sealed with the next key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next: Option<Box<File>>,
    /// The key before this one, sealed with it, for the receipts that still need it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    older: Option<Vec<u8>>,
    /// When this key took over from another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    renewed: Option<Timestamp>,
}

/// The key, sealed for any one of several secrets.
#[derive(Clone, Serialize, Deserialize)]
struct Seal {
    #[serde(flatten)]
    stretch: Stretch,
    boxes: Vec<Vec<u8>>,
}

/// The recovery codes. A backup can't take the seal along, since it holds the key
/// of this server, so it takes what `Keybox::new_codes` got as their marks.
#[derive(Clone, Serialize, Deserialize)]
struct Codes {
    #[serde(flatten)]
    seal: Seal,
    #[serde(default)]
    marks: Vec<Vec<u8>>,
}

impl Codes {
    fn use_up(&mut self, at: usize) {
        self.seal.boxes.remove(at);
        // Older files have no marks.
        if at < self.marks.len() {
            self.marks.remove(at);
        }
    }
}

/// The seal of a password that is on its way into the database.
pub struct Coming(Vec<Vec<u8>>);

impl Seal {
    fn new(key: &Key, what: &str, secrets: &[String]) -> anyhow::Result<Seal> {
        let stretch = Stretch::new()?;
        let lock = |secret: &String| vault(&stretch, secret)?.seal_bytes(key, what.as_bytes());
        Ok(Seal { boxes: secrets.iter().map(lock).collect::<anyhow::Result<_>>()?, stretch })
    }

    /// The key and which of the boxes the secret opened.
    fn open(&self, what: &str, secret: &str) -> Option<(Key, usize)> {
        let vault = vault(&self.stretch, secret).ok()?;
        self.boxes.iter().enumerate().find_map(|(i, sealed)| Some((vault.unseal_bytes(sealed, what.as_bytes()).ok()?.try_into().ok()?, i)))
    }
}

fn vault(stretch: &Stretch, secret: &str) -> anyhow::Result<Vault> {
    Ok(Vault::with(stretch.key(secret).context("the key file is damaged")?))
}

fn keep_older(key: &Key) -> Vault {
    Vault::with(mac(key, "older"))
}

fn password_of(person: i64) -> String {
    format!("password {person}")
}

impl File {
    fn holding(key: &Key) -> File {
        File {
            version: 1,
            key: Some(*key),
            machine: None,
            sealed_to: None,
            passwords: BTreeMap::new(),
            codes: None,
            check: mac(key, "check"),
            next: None,
            older: None,
            renewed: None,
        }
    }

    fn opened_on(&self, machine: &Ids) -> Option<Key> {
        let seal = self.machine.as_ref()?;
        machine.good.iter().chain(&machine.weak).find_map(|id| seal.open("machine", id)).map(|(key, _)| key)
    }

    fn opened_by(&self, password: &str) -> Option<Key> {
        self.passwords.iter().find_map(|(person, seals)| seals.iter().find_map(|s| s.open(&password_of(*person), password))).map(|(key, _)| key)
    }

    /// The key and which of the recovery codes it was.
    fn opened_by_code(&self, typed: &str) -> Option<(Key, usize)> {
        self.codes.as_ref()?.seal.open("code", &plain_code(typed)?)
    }

    fn is_damaged(&self, key: Option<Key>) -> bool {
        key.is_some_and(|key| self.check != mac(&key, "check"))
    }
}

impl Inner {
    fn open_key(&self) -> anyhow::Result<Key> {
        self.key.context("the key is locked")
    }

    /// What is sealed with a key that is about to go would go with it.
    fn must_stay(&self) -> Result {
        if self.file.next.is_some() { Err(Error::Busy) } else { Ok(()) }
    }
}

impl Keybox {
    /// Reads the file or makes one with a new key. It comes back locked where
    /// this machine does not open it.
    pub fn open(path: &Path) -> anyhow::Result<Keybox> {
        let data = path.parent().and_then(machine::device);
        Keybox::on(path, machine::ids(Path::new("/sys"), data.as_deref()))
    }

    /// The same on a machine that is known by these identifiers.
    pub fn on(path: &Path, machine: Ids) -> anyhow::Result<Keybox> {
        clear_unfinished(path)?;
        let file: Option<File> = match std::fs::read(path) {
            Ok(text) => Some(serde_json::from_slice(&text).with_context(|| format!("{} is damaged", path.display()))?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
        };
        let Some(file) = file else {
            let keybox = Keybox::holding(random()?, Some(path.to_owned()), machine);
            let first = keybox.inner().file.clone();
            keybox.write(&first).with_context(|| format!("write {}", path.display()))?;
            return Ok(keybox);
        };
        if !(1..=VERSION).contains(&file.version) {
            bail!("{} was written by a newer version of CashCalibur", path.display());
        }
        let sealed = file.opened_on(&machine);
        let mut key = file.key.or(sealed);
        let next = file.next.as_ref().and_then(|next| next.key.or_else(|| next.opened_on(&machine)));
        if file.is_damaged(key) || file.next.as_ref().is_some_and(|file| file.is_damaged(next)) {
            bail!("{} is damaged", path.display());
        }
        // Either of the two may be the one that opens the database.
        if file.next.is_some() && next.is_none() {
            key = None;
        }
        let keybox = Keybox { path: Some(path.to_owned()), machine, held: sealed.is_some(), inner: Mutex::new(Inner { key, next, file }) };
        // The key is open either way, and the next start tries again.
        if key.is_some()
            && let Err(e) = keybox.change(&mut keybox.inner(), |_| {})
        {
            tracing::warn!("seal the key to this machine: {e:#}");
        }
        Ok(keybox)
    }

    pub fn in_memory() -> Keybox {
        Keybox::holding([0; 32], None, Ids::default())
    }

    fn holding(key: Key, path: Option<PathBuf>, machine: Ids) -> Keybox {
        Keybox { path, machine, held: false, inner: Mutex::new(Inner { key: Some(key), next: None, file: File::holding(&key) }) }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The key for one purpose, or None while it is locked.
    pub fn key(&self, purpose: &str) -> Option<Key> {
        self.inner().key.map(|key| mac(&key, purpose))
    }

    pub fn state(&self) -> State {
        let inner = self.inner();
        State {
            locked: inner.key.is_none(),
            readable: inner.key.is_some_and(|key| inner.file.key.is_some() || inner.file.sealed_to != self.mark(&key)),
            recoverable: inner.file.passwords.contains_key(&OWNER),
            codes: inner.file.codes.as_ref().map_or(0, |c| c.seal.boxes.len()),
        }
    }

    /// Opens the key with a password or a recovery code, which is used up, and
    /// seals it to this machine. False if the secret is neither.
    pub fn unlock(&self, secret: &str) -> Result<bool> {
        let mut inner = self.inner();
        if inner.key.is_some() && inner.next.is_some() == inner.file.next.is_some() {
            return Ok(true);
        }
        let (key, used) = match inner.file.opened_by(secret) {
            Some(key) => (key, None),
            None => match inner.file.opened_by_code(secret) {
                Some((key, at)) => (key, Some(at)),
                None => return Ok(false),
            },
        };
        inner.key = Some(key);
        // No code opens this one, since nobody has been shown any for it.
        inner.next = inner.file.next.as_ref().and_then(|next| next.opened_by(secret));
        let done = self.change(&mut inner, |file| {
            if let Some((codes, at)) = file.codes.as_mut().zip(used) {
                codes.use_up(at);
            }
        });
        // Open but not written down, it would be locked again after a restart.
        if done.is_err() {
            (inner.key, inner.next) = (None, None);
        }
        done?;
        Ok(true)
    }

    /// Lets a new password open the key beside the one so far, until
    /// `set_password` tells which of them it is. `withdraw` takes back what this
    /// returns.
    pub fn announce(&self, password: &str) -> Result<Coming> {
        let mut inner = self.inner();
        inner.must_stay()?;
        let seal = Seal::new(&inner.open_key()?, &password_of(OWNER), &[password.to_owned()])?;
        let coming = Coming(seal.boxes.clone());
        let mut next = inner.file.clone();
        next.passwords.entry(OWNER).or_default().push(seal);
        self.write(&next)?;
        inner.file = next;
        Ok(coming)
    }

    /// Takes an announced password off the key again.
    pub fn withdraw(&self, coming: &Coming) -> Result {
        Ok(self.change(&mut self.inner(), |file| {
            let Some(seals) = file.passwords.get_mut(&OWNER) else { return };
            seals.retain(|seal| seal.boxes != coming.0);
            if seals.is_empty() {
                file.passwords.remove(&OWNER);
            }
        })?)
    }

    /// Makes this the one password that opens the key.
    pub fn set_password(&self, password: &str) -> Result {
        let mut inner = self.inner();
        let key = inner.open_key()?;
        let what = password_of(OWNER);
        let known = inner.file.passwords.get(&OWNER).and_then(|seals| seals.iter().find(|s| s.open(&what, password).is_some())).cloned();
        let seal = match known {
            Some(seal) => seal,
            None => Seal::new(&key, &what, &[password.to_owned()])?,
        };
        Ok(self.change(&mut inner, |file| file.passwords = BTreeMap::from([(OWNER, vec![seal])]))?)
    }

    /// Takes the passwords of invited people away, but only beside the owner's,
    /// so that one is left that opens the key elsewhere.
    pub fn keep_to_owner(&self) -> Result {
        Ok(self.change(&mut self.inner(), |file| {
            if file.passwords.contains_key(&OWNER) {
                file.passwords.retain(|person, _| *person == OWNER);
            }
        })?)
    }

    /// Takes every password and the recovery codes away.
    pub fn forget_passwords(&self) -> Result {
        Ok(self.change(&mut self.inner(), |file| {
            file.passwords.clear();
            file.codes = None;
        })?)
    }

    /// Fresh recovery codes in place of the ones so far, kept nowhere else. The
    /// mark of a code recognizes it where this key is not.
    pub fn new_codes(&self, mark: impl Fn(&str) -> Vec<u8>) -> Result<Vec<String>> {
        let mut inner = self.inner();
        inner.must_stay()?;
        let key = inner.open_key()?;
        if inner.file.passwords.is_empty() {
            return Err(Error::Invalid("password_first"));
        }
        let codes = (0..CODES).map(|_| new_code()).collect::<Result<Vec<_>>>()?;
        let made = Codes { seal: Seal::new(&key, "code", &codes)?, marks: codes.iter().map(|code| mark(code)).collect() };
        self.change(&mut inner, |file| file.codes = Some(made))?;
        Ok(codes.iter().map(|code| grouped(code)).collect())
    }

    /// The marks of the recovery codes that are left.
    pub fn marks(&self) -> Vec<Vec<u8>> {
        self.inner().file.codes.as_ref().map_or_else(Vec::new, |c| c.marks.clone())
    }

    /// Whether this is one of the recovery codes. It takes a moment.
    pub fn has_code(&self, typed: &str) -> bool {
        self.inner().file.opened_by_code(typed).is_some()
    }

    /// Uses a recovery code up. False if it is none.
    pub fn use_code(&self, typed: &str) -> Result<bool> {
        let mut inner = self.inner();
        let Some((_, at)) = inner.file.opened_by_code(typed) else { return Ok(false) };
        self.change(&mut inner, |file| {
            if let Some(codes) = &mut file.codes {
                codes.use_up(at);
            }
        })?;
        Ok(true)
    }

    pub fn drop_codes(&self) -> Result {
        Ok(self.change(&mut self.inner(), |file| file.codes = None)?)
    }

    /// Has another key ready beside the one so far, which this password opens. It
    /// counts from `take_over` on.
    pub fn prepare(&self, password: &str) -> Result {
        let mut inner = self.inner();
        inner.must_stay()?;
        if inner.file.older.is_some() {
            return Err(Error::Busy);
        }
        let key = random()?;
        let mut next = File::holding(&key);
        next.passwords = BTreeMap::from([(OWNER, vec![Seal::new(&key, &password_of(OWNER), &[password.to_owned()])?])]);
        self.fit(&key, &mut next)?;
        self.change(&mut inner, |file| file.next = Some(Box::new(next)))?;
        inner.next = Some(key);
        Ok(())
    }

    /// Whether another key is ready.
    pub fn is_prepared(&self) -> bool {
        self.inner().file.next.is_some()
    }

    /// Whether something is still to be done for another key.
    pub fn is_changing(&self) -> bool {
        let inner = self.inner();
        inner.file.next.is_some() || inner.file.older.is_some()
    }

    /// The key that is ready, for one purpose, or None while it is locked.
    pub fn next(&self, purpose: &str) -> Option<Key> {
        self.inner().next.map(|key| mac(&key, purpose))
    }

    /// Puts the key that is ready in the place of the one so far, and takes all
    /// that opened that one away.
    pub fn take_over(&self) -> anyhow::Result<()> {
        let mut inner = self.inner();
        let old = inner.open_key()?;
        let (key, next) = inner.next.zip(inner.file.next.as_deref()).context("no other key is open")?;
        let mut file = File { older: Some(keep_older(&key).seal_bytes(&old, b"")?), renewed: Some(Timestamp::now()), ..next.clone() };
        self.fit(&key, &mut file)?;
        self.write(&file)?;
        *inner = Inner { key: Some(key), next: None, file };
        Ok(())
    }

    /// Goes on with the key so far.
    pub fn give_up(&self) -> anyhow::Result<()> {
        let mut inner = self.inner();
        self.change(&mut inner, |file| file.next = None)?;
        inner.next = None;
        Ok(())
    }

    /// The key before this one, for one purpose, while something may need it.
    pub fn older(&self, purpose: &str) -> Option<Key> {
        let inner = self.inner();
        let older = keep_older(&inner.key?).unseal_bytes(inner.file.older.as_ref()?, b"").ok()?;
        Some(mac(&older.try_into().ok()?, purpose))
    }

    pub fn forget_older(&self) -> anyhow::Result<()> {
        self.change(&mut self.inner(), |file| file.older = None)
    }

    /// When the key took over from another one.
    pub fn renewed(&self) -> Option<Timestamp> {
        self.inner().file.renewed
    }

    /// Writes the file with an edit, unless it stays as it is, and only then
    /// goes by it.
    fn change(&self, inner: &mut Inner, edit: impl FnOnce(&mut File)) -> anyhow::Result<()> {
        let mut next = inner.file.clone();
        edit(&mut next);
        self.fit(&inner.open_key()?, &mut next)?;
        if serde_json::to_vec(&next)? != serde_json::to_vec(&inner.file)? {
            self.write(&next)?;
            inner.file = next;
        }
        Ok(())
    }

    /// Seals the key to this machine as soon as a password opens it elsewhere.
    fn fit(&self, key: &Key, file: &mut File) -> anyhow::Result<()> {
        if file.passwords.is_empty() {
            (file.key, file.machine, file.sealed_to) = (Some(*key), None, None);
            return Ok(());
        }
        let here = self.mark(key);
        if here.is_none() {
            // A seal that opens here beats a readable key, however weak it is.
            if !self.held || file.machine.is_none() {
                (file.key, file.machine, file.sealed_to) = (Some(*key), None, None);
            }
            return Ok(());
        }
        file.key = None;
        if file.sealed_to != here {
            (file.machine, file.sealed_to) = (Some(Seal::new(key, "machine", &self.machine.good)?), here);
        }
        Ok(())
    }

    /// What tells a seal to the good names of this machine, if it has any.
    fn mark(&self, key: &Key) -> Option<Key> {
        let good = &self.machine.good;
        (!good.is_empty()).then(|| mac(key, &format!("machine {}", good.join("|"))))
    }

    /// A crash leaves either the old file or the new one.
    fn write(&self, file: &File) -> anyhow::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
        let folder = path.parent().context("the key file has no folder")?;
        // Only its owner can read what tempfile makes.
        let mut new = Builder::new().prefix(UNFINISHED).tempfile_in(folder)?;
        // A version that knows nothing of a second key would lose it.
        let version = if file.next.is_some() || file.older.is_some() { 2 } else { 1 };
        new.write_all(&serde_json::to_vec(&File { version, ..file.clone() })?)?;
        new.as_file().sync_all()?;
        new.persist(path)?;
        sync_folder(folder);
        Ok(())
    }
}

/// Before the owner's password is written into the database: lets it open the
/// key beside the one so far, so that whatever breaks off in between, the
/// password that counts still opens the key. The change must not go on without it.
pub async fn password_coming(app: &App, password: &str) -> Result<Coming> {
    let password = password.to_owned();
    with(app, move |app| app.keybox.announce(&password)).await
}

/// After the owner's password was written into the database, and whenever the
/// owner signs in with it: from then on it is the only one that opens the key.
/// The next sign-in makes up for a failure.
pub async fn password_used(app: &App, password: &str) {
    let password = password.to_owned();
    if let Err(e) = with(app, move |app| app.keybox.set_password(&password)).await {
        tracing::error!("seal the key with a password: {e:?}");
    }
}

/// After a password that was announced did not get into the database.
pub async fn password_refused(app: &App, coming: Coming) {
    if let Err(e) = with(app, move |app| app.keybox.withdraw(&coming)).await {
        tracing::error!("take a refused password off the key: {e:?}");
    }
    password_gone(app).await;
}

/// After the owner's password was taken out of the database. The next start
/// makes up for a failure.
pub async fn password_gone(app: &App) {
    if let Err(e) = with(app, |app| follow(&app.keybox, &app.db())).await {
        tracing::error!("take a password off the key: {e:?}");
    }
}

/// Leaves the key to the owner's password, or readable where there is none.
pub fn follow(keybox: &Keybox, db: &Connection) -> Result {
    if auth::password_set(db)? { keybox.keep_to_owner() } else { keybox.forget_passwords() }
}

pub async fn codes_left(app: &App) -> Result<usize> {
    with(app, |app| Ok(app.keybox.state().codes)).await
}

/// New recovery codes for the owner, in place of all there are.
pub async fn codes(app: &App) -> Result<Vec<String>> {
    with(app, |app| {
        let mark = auth::marker(app, &app.db())?;
        let codes = app.keybox.new_codes(mark)?;
        auth::drop_codes(&app.db(), OWNER)?;
        Ok(codes)
    })
    .await
}

async fn with<T: Send + 'static>(app: &App, work: impl FnOnce(&App) -> Result<T> + Send + 'static) -> Result<T> {
    let app = app.clone();
    tokio::task::spawn_blocking(move || work(&app)).await?
}

pub async fn look(Shared(app): Shared<App>, Extension(who): Extension<Who>) -> Result<Json<Value>> {
    who.must_own()?;
    let (state, renewed) = with(&app, |app| Ok((app.keybox.state(), app.keybox.renewed()))).await?;
    Ok(Json(json!({ "sealed": state.recoverable, "readable": state.readable, "codes": state.codes, "renewed": renewed })))
}

/// Shows new recovery codes this one time.
pub async fn renew_codes(Shared(app): Shared<App>, Extension(who): Extension<Who>, caller: Caller) -> Result<Response, Refusal> {
    who.must_own()?;
    // A new password in the meantime would end the session, not the codes.
    let _turn = app.sign_in_turn.lock().await;
    auth::must_be_fresh(&app, &caller)?;
    let codes = codes(&app).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(json!({ "codes": codes }))).into_response())
}

/// The key may lie readable in what a crash has left of a write.
fn clear_unfinished(path: &Path) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(path.parent().context("the key file has no folder")?)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(UNFINISHED) {
            std::fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// The label is part of every key in use, so it stays as it is whatever the app is called.
fn mac(key: &Key, text: &str) -> Key {
    let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), format!("coinrealm {text}").as_bytes());
    let mut out = [0; 32];
    out.copy_from_slice(tag.as_ref());
    out
}

fn new_code() -> Result<String> {
    let mut code = String::new();
    // Bytes past the last whole round would favour the first signs.
    let whole = 256 - 256 % CODE_SIGNS.len();
    while code.len() < CODE_LENGTH {
        let at = usize::from(random::<1>()?[0]);
        if at < whole {
            code.push(char::from(CODE_SIGNS[at % CODE_SIGNS.len()]));
        }
    }
    Ok(code)
}

fn grouped(code: &str) -> String {
    let groups: Vec<_> = (0..code.len()).step_by(5).map(|at| &code[at..at + 5]).collect();
    groups.join("-")
}

/// Whether this has the shape of a recovery code.
pub fn like_a_code(typed: &str) -> bool {
    plain_code(typed).is_some()
}

/// A code without what people put between its signs, or None for what cannot
/// be one.
fn plain_code(typed: &str) -> Option<String> {
    let code = typed.replace([' ', '-'], "").to_lowercase();
    (code.len() == CODE_LENGTH && code.bytes().all(|b| CODE_SIGNS.contains(&b))).then_some(code)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::db;

    const HOME: &str = "server-one";

    fn mark(code: &str) -> Vec<u8> {
        code.into()
    }

    struct Disk(TempDir);

    impl Disk {
        fn new() -> Disk {
            Disk(TempDir::new().unwrap())
        }

        fn path(&self) -> PathBuf {
            self.0.path().join("key")
        }

        fn on(&self, machine: &[&str]) -> Keybox {
            self.known_by(machine, &[])
        }

        fn known_by(&self, good: &[&str], weak: &[&str]) -> Keybox {
            let list = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect();
            Keybox::on(&self.path(), Ids { good: list(good), weak: list(weak) }).unwrap()
        }

        fn text(&self) -> String {
            std::fs::read_to_string(self.path()).unwrap()
        }
    }

    fn locked(keybox: &Keybox) -> bool {
        keybox.state().locked
    }

    #[test]
    fn the_same_machine_opens_the_key_by_itself() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        let key = keybox.key("database");
        keybox.set_password("open sesame").unwrap();
        assert!(!disk.text().contains(HOME));
        assert!(serde_json::from_str::<File>(&disk.text()).unwrap().key.is_none());
        let again = disk.on(&[HOME]);
        assert_eq!(again.key("database"), key);
        assert_eq!(again.state(), State { locked: false, readable: false, recoverable: true, codes: 0 });
    }

    #[test]
    fn every_purpose_and_every_folder_has_a_key_of_its_own() {
        let keybox = Disk::new().on(&[]);
        assert_ne!(keybox.key("database"), keybox.key("vault"));
        assert_ne!(keybox.key("database"), Disk::new().on(&[]).key("database"));
    }

    #[test]
    fn another_machine_needs_a_password_once() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        let key = keybox.key("database");
        keybox.set_password("open sesame").unwrap();

        let moved = disk.on(&["server-two"]);
        assert!(locked(&moved) && moved.key("database").is_none());
        assert!(moved.set_password("mine").is_err());
        assert!(!moved.unlock("wrong").unwrap());
        assert!(moved.unlock("open sesame").unwrap());
        assert_eq!(moved.key("database"), key);
        assert_eq!(disk.on(&["server-two"]).key("database"), key);
        assert!(locked(&disk.on(&[HOME])));
    }

    #[test]
    fn only_the_latest_password_opens_the_key() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        for password in ["first", "second"] {
            keybox.set_password(password).unwrap();
        }
        assert!(!disk.on(&["elsewhere"]).unlock("first").unwrap());
        assert!(disk.on(&["elsewhere"]).unlock("second").unwrap());
    }

    #[test]
    fn a_password_on_its_way_opens_the_key_beside_the_one_so_far() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        keybox.set_password("first").unwrap();
        keybox.announce("second").unwrap();
        let crashed = disk.text();
        for password in ["first", "second"] {
            std::fs::write(disk.path(), &crashed).unwrap();
            assert!(disk.on(&["elsewhere"]).unlock(password).unwrap(), "{password}");
        }
        // Whichever of them the next sign-in proves is the one that stays.
        for (used, gone) in [("first", "second"), ("second", "first")] {
            std::fs::write(disk.path(), &crashed).unwrap();
            disk.on(&[HOME]).set_password(used).unwrap();
            assert!(!disk.on(&["elsewhere"]).unlock(gone).unwrap(), "{gone}");
            assert!(disk.on(&["elsewhere"]).unlock(used).unwrap(), "{used}");
        }
    }

    #[test]
    fn a_refused_password_opens_nothing() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        let refused = keybox.announce("too early").unwrap();
        keybox.withdraw(&refused).unwrap();
        assert_eq!(keybox.state(), State { locked: false, readable: true, recoverable: false, codes: 0 });

        keybox.set_password("first").unwrap();
        let refused = keybox.announce("second").unwrap();
        keybox.withdraw(&refused).unwrap();
        assert!(!disk.on(&["elsewhere"]).unlock("second").unwrap());
        assert!(disk.on(&["elsewhere"]).unlock("first").unwrap());
    }

    #[test]
    fn a_first_password_that_was_never_taken_leaves_the_key_readable() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        let key = keybox.key("database");
        keybox.announce("never taken").unwrap();
        assert!(keybox.state().readable);
        assert_eq!(disk.on(&["elsewhere"]).key("database"), key);
        let again = disk.on(&["elsewhere"]);
        again.forget_passwords().unwrap();
        assert!(again.state().readable);
        assert_eq!(disk.on(&[HOME]).key("database"), key);
    }

    #[test]
    fn a_known_password_leaves_the_file_alone() {
        let disk = Disk::new();
        disk.on(&["disk one", "disk two"]).set_password("open sesame").unwrap();
        let before = disk.text();
        let keybox = disk.on(&["disk one", "disk two"]);
        keybox.set_password("open sesame").unwrap();
        keybox.keep_to_owner().unwrap();
        assert_eq!(disk.text(), before);
    }

    #[test]
    fn a_recovery_code_opens_the_key_once() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        keybox.set_password("forgotten").unwrap();
        let codes = keybox.new_codes(mark).unwrap();
        assert_eq!((codes.len(), keybox.state().codes), (5, 5));
        for (used, code) in codes.iter().enumerate() {
            let moved = disk.on(&[&format!("moved {used}")]);
            assert!(moved.unlock(&format!(" {}", code.to_uppercase())).unwrap());
            assert_eq!(moved.state().codes, 4 - used);
            assert!(!disk.on(&["further"]).unlock(code).unwrap());
        }
        assert!(disk.on(&["further"]).unlock("forgotten").unwrap());
    }

    #[test]
    fn a_recovery_code_is_used_up_without_a_locked_key() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        keybox.set_password("mine").unwrap();
        let codes = keybox.new_codes(mark).unwrap();
        assert!(keybox.has_code(&codes[0]) && !keybox.has_code("mine") && !keybox.has_code(&"a".repeat(CODE_LENGTH)));
        assert!(keybox.use_code(&codes[0]).unwrap() && !keybox.use_code(&codes[0]).unwrap());
        assert_eq!((keybox.state().codes, disk.on(&[HOME]).state().codes), (4, 4));
        assert!(!disk.on(&["elsewhere"]).unlock(&codes[0]).unwrap());
        assert!(disk.on(&["elsewhere"]).unlock(&codes[1]).unwrap());
    }

    #[test]
    fn a_mark_goes_with_its_recovery_code() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        keybox.set_password("mine").unwrap();
        let codes = keybox.new_codes(mark).unwrap();
        keybox.use_code(&codes[1]).unwrap();
        disk.on(&["elsewhere"]).unlock(&codes[3]).unwrap();
        let left: Vec<_> = [0, 2, 4].map(|at: usize| mark(&codes[at].replace('-', ""))).into();
        assert_eq!(disk.on(&[HOME]).marks(), left);
    }

    #[test]
    fn new_codes_replace_the_old_ones() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        assert_eq!(keybox.new_codes(mark).unwrap_err().code(), "password_first");
        keybox.set_password("forgotten").unwrap();
        let old = keybox.new_codes(mark).unwrap();
        let new = keybox.new_codes(mark).unwrap();
        assert!(!disk.on(&["elsewhere"]).unlock(&old[0]).unwrap());
        assert!(disk.on(&["elsewhere"]).unlock(&new[0]).unwrap());
    }

    #[test]
    fn the_codes_go_with_the_password() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        keybox.set_password("mine").unwrap();
        keybox.new_codes(mark).unwrap();
        assert_eq!(keybox.state(), State { locked: false, readable: false, recoverable: true, codes: 5 });
        keybox.forget_passwords().unwrap();
        assert_eq!(keybox.state(), State { locked: false, readable: true, recoverable: false, codes: 0 });
        assert_eq!(disk.on(&["elsewhere"]).key("database"), keybox.key("database"));
    }

    /// Writes the file the way older versions did, which sealed the key with the
    /// password of everybody.
    fn seal_for(disk: &Disk, people: &[(i64, &str)]) {
        let keybox = disk.on(&[HOME]);
        let mut inner = keybox.inner();
        let key = inner.open_key().unwrap();
        let seal = |(person, password): &(i64, &str)| (*person, vec![Seal::new(&key, &password_of(*person), &[password.to_string()]).unwrap()]);
        keybox.change(&mut inner, |file| file.passwords = people.iter().map(seal).collect()).unwrap();
    }

    fn household(owner: Option<&str>) -> Connection {
        let db = db::in_memory().unwrap();
        db.execute("UPDATE person SET password = ? WHERE owner", [owner]).unwrap();
        db.execute("INSERT INTO person (name, password) VALUES ('Kim', 'a hash')", []).unwrap();
        db
    }

    #[test]
    fn invited_people_lose_the_key_at_the_next_start() {
        let disk = Disk::new();
        seal_for(&disk, &[(1, "mine"), (2, "yours")]);
        let codes = disk.on(&[HOME]).new_codes(mark).unwrap();
        follow(&disk.on(&[HOME]), &household(Some("a hash"))).unwrap();
        for (secret, opens) in [("yours", false), ("mine", true), (&codes[0], true)] {
            let copy = Disk::new();
            std::fs::copy(disk.path(), copy.path()).unwrap();
            assert_eq!(copy.on(&["elsewhere"]).unlock(secret).unwrap(), opens, "{secret}");
        }
        assert!(!locked(&disk.on(&[HOME])));
    }

    #[test]
    fn the_password_of_an_invited_person_stays_until_the_owner_has_signed_in() {
        let disk = Disk::new();
        seal_for(&disk, &[(2, "yours")]);
        let keybox = disk.on(&["elsewhere"]);
        assert!(keybox.unlock("yours").unwrap());
        follow(&keybox, &household(Some("a hash"))).unwrap();
        assert_eq!(keybox.state(), State { locked: false, readable: false, recoverable: false, codes: 0 });
        assert!(disk.on(&["further"]).unlock("yours").unwrap());

        disk.on(&["further"]).set_password("mine").unwrap();
        assert!(!disk.on(&["elsewhere"]).unlock("yours").unwrap());
        assert!(disk.on(&["elsewhere"]).unlock("mine").unwrap());
    }

    #[test]
    fn the_key_is_readable_where_only_an_invited_person_has_a_password() {
        let disk = Disk::new();
        seal_for(&disk, &[(2, "yours")]);
        follow(&disk.on(&[HOME]), &household(None)).unwrap();
        assert!(disk.on(&["elsewhere"]).state().readable);
    }

    #[test]
    fn invited_people_keep_the_key_when_the_file_cannot_be_written() {
        let disk = Disk::new();
        seal_for(&disk, &[(1, "mine"), (2, "yours")]);
        let before = disk.text();
        let mut keybox = disk.on(&[HOME]);
        keybox.path = Some(disk.0.path().join("gone/key"));
        assert!(follow(&keybox, &household(Some("a hash"))).is_err());
        assert_eq!(disk.text(), before);
        assert!(!locked(&disk.on(&[HOME])));
    }

    #[test]
    fn a_machine_nothing_tells_apart_keeps_the_key_readable() {
        let disk = Disk::new();
        let keybox = disk.on(&[]);
        keybox.set_password("open sesame").unwrap();
        assert_eq!(keybox.state(), State { locked: false, readable: true, recoverable: true, codes: 0 });
        assert!(!disk.on(&[HOME]).state().readable);
        assert!(locked(&disk.on(&["elsewhere"])));
    }

    #[test]
    fn a_seal_to_a_weak_name_is_not_swapped_for_a_readable_key() {
        let disk = Disk::new();
        let keybox = disk.on(&["disk one", "disk two"]);
        keybox.set_password("open sesame").unwrap();
        let before = disk.text();
        let again = disk.known_by(&[], &["disk two"]);
        assert_eq!(again.key("database"), keybox.key("database"));
        assert_eq!(disk.text(), before);
        assert_eq!(again.state(), State { locked: false, readable: true, recoverable: true, codes: 0 });

        again.new_codes(mark).unwrap();
        again.set_password("another").unwrap();
        assert!(serde_json::from_str::<File>(&disk.text()).unwrap().key.is_none());
        assert!(!locked(&disk.known_by(&[], &["disk one"])));
        assert!(locked(&disk.on(&["elsewhere"])));
    }

    #[test]
    fn a_good_name_takes_the_place_of_a_weak_one() {
        let disk = Disk::new();
        disk.on(&["data disk"]).set_password("open sesame").unwrap();
        let before = disk.text();
        let mut keybox = disk.known_by(&[], &["data disk"]);
        keybox.machine = Ids { good: vec!["board".into()], weak: vec!["data disk".into()] };
        keybox.path = Some(disk.0.path().join("gone/key"));
        assert!(keybox.keep_to_owner().is_err());
        assert_eq!((disk.text(), keybox.state().readable), (before, true));

        assert!(!disk.known_by(&["board"], &["data disk"]).state().readable);
        assert!(!locked(&disk.on(&["board"])));
        assert!(locked(&disk.on(&["data disk"])));
    }

    #[test]
    fn a_machine_without_a_good_name_asks_for_the_password_once() {
        let disk = Disk::new();
        disk.on(&[HOME]).set_password("open sesame").unwrap();
        assert!(disk.known_by(&[], &["data disk"]).unlock("open sesame").unwrap());
        assert_eq!(disk.on(&[]).state(), State { locked: false, readable: true, recoverable: true, codes: 0 });
    }

    #[test]
    fn a_weak_name_never_seals_the_key() {
        let disk = Disk::new();
        let keybox = disk.known_by(&[], &["data disk"]);
        keybox.set_password("open sesame").unwrap();
        assert!(keybox.state().readable && !locked(&disk.on(&["elsewhere"])));
    }

    #[test]
    fn the_seal_follows_the_disks_as_they_are_replaced() {
        let disk = Disk::new();
        let keybox = disk.on(&["disk one", "disk two"]);
        keybox.set_password("open sesame").unwrap();
        for disks in [["disk two", "disk three"], ["disk three", "disk four"]] {
            assert_eq!(disk.on(&disks).key("database"), keybox.key("database"), "{disks:?}");
        }
        for gone in ["disk one", "disk two"] {
            assert!(locked(&disk.on(&[gone])), "{gone}");
        }
    }

    /// A home with a password and codes, where another key is ready.
    fn prepared(disk: &Disk) -> (Keybox, Vec<String>) {
        let keybox = disk.on(&[HOME]);
        keybox.set_password("new").unwrap();
        let codes = keybox.new_codes(mark).unwrap();
        keybox.prepare("new").unwrap();
        (keybox, codes)
    }

    #[test]
    fn a_key_that_is_ready_waits_beside_the_one_so_far() {
        let disk = Disk::new();
        let (keybox, _) = prepared(&disk);
        let keys = (keybox.key("database"), keybox.next("database"));
        assert!(keys.0.is_some() && keys.1.is_some() && keys.0 != keys.1);

        let again = disk.on(&[HOME]);
        assert_eq!((again.key("database"), again.next("database")), keys);
        let file: File = serde_json::from_str(&disk.text()).unwrap();
        assert!(file.version == 2 && file.key.is_none() && file.next.unwrap().key.is_none());

        let moved = disk.on(&["elsewhere"]);
        assert!(locked(&moved) && moved.next("database").is_none() && moved.is_prepared());
        assert!(moved.unlock("new").unwrap());
        assert_eq!((moved.key("database"), moved.next("database")), keys);
    }

    #[test]
    fn a_key_takes_over_from_the_one_before() {
        let disk = Disk::new();
        let (keybox, codes) = prepared(&disk);
        let (old, new) = (keybox.key("vault"), keybox.next("vault"));
        assert!(keybox.renewed().is_none());
        keybox.take_over().unwrap();
        for keybox in [keybox, disk.on(&[HOME])] {
            assert_eq!((keybox.key("vault"), keybox.older("vault"), keybox.is_prepared()), (new, old, false));
            assert_eq!(keybox.state(), State { locked: false, readable: false, recoverable: true, codes: 0 });
        }
        assert!(!disk.on(&["elsewhere"]).unlock(&codes[0]).unwrap());
        assert!(disk.on(&["elsewhere"]).unlock("new").unwrap());

        let keybox = disk.on(&["elsewhere"]);
        keybox.forget_older().unwrap();
        for keybox in [keybox, disk.on(&["elsewhere"])] {
            assert_eq!((keybox.key("vault"), keybox.older("vault")), (new, None));
            assert!(keybox.renewed().is_some());
        }
        assert!(disk.text().contains("\"version\":1"));
    }

    #[test]
    fn a_key_that_was_given_up_leaves_the_one_so_far() {
        let disk = Disk::new();
        let keybox = disk.on(&[HOME]);
        keybox.set_password("new").unwrap();
        let before = (disk.text(), keybox.key("vault"));
        keybox.prepare("new").unwrap();
        assert_ne!(disk.text(), before.0);
        keybox.give_up().unwrap();
        assert_eq!((disk.text(), keybox.key("vault")), before);
        assert!(keybox.next("vault").is_none() && keybox.renewed().is_none());
    }

    #[test]
    fn nothing_is_sealed_with_a_key_that_is_about_to_go() {
        let disk = Disk::new();
        let (keybox, _) = prepared(&disk);
        assert_eq!(keybox.prepare("newer").unwrap_err().code(), "busy");
        assert_eq!(keybox.new_codes(mark).unwrap_err().code(), "busy");
        assert!(keybox.announce("newer").is_err_and(|e| e.code() == "busy"));
        keybox.take_over().unwrap();
        keybox.new_codes(mark).unwrap();
        keybox.set_password("newer").unwrap();
        assert!(keybox.older("vault").is_some());
        assert_eq!(keybox.prepare("newer").unwrap_err().code(), "busy", "a receipt may need the older one");
        keybox.forget_older().unwrap();
        keybox.prepare("newer").unwrap();
    }

    #[test]
    fn a_recovery_code_does_not_open_the_key_that_is_ready() {
        let disk = Disk::new();
        let (_, codes) = prepared(&disk);
        let moved = disk.on(&["elsewhere"]);
        assert!(moved.unlock(&codes[0]).unwrap());
        assert!(moved.key("database").is_some() && moved.next("database").is_none());
        let again = disk.on(&["elsewhere"]);
        assert!(locked(&again), "the database may need the other one");
        assert!(!moved.unlock("wrong").unwrap());
        for keybox in [moved, again] {
            assert!(keybox.unlock("new").unwrap());
            assert!(keybox.next("database").is_some());
        }
    }

    #[test]
    fn both_keys_are_readable_where_nothing_tells_the_machine_apart() {
        let disk = Disk::new();
        let keybox = disk.on(&[]);
        keybox.set_password("new").unwrap();
        keybox.prepare("new").unwrap();
        assert!(keybox.next("database").is_some());
        assert_eq!(disk.on(&["elsewhere"]).next("database"), keybox.next("database"));
        keybox.take_over().unwrap();
        assert_eq!(keybox.state(), State { locked: false, readable: true, recoverable: true, codes: 0 });
        assert!(!disk.on(&[HOME]).state().readable);
    }

    #[test]
    fn a_second_key_that_cannot_be_written_changes_nothing() {
        let disk = Disk::new();
        let gone = Some(disk.0.path().join("gone/key"));
        let mut keybox = disk.on(&[HOME]);
        keybox.set_password("new").unwrap();
        keybox.path = gone.clone();
        let before = disk.text();
        assert!(keybox.prepare("new").is_err());
        assert!(!keybox.is_prepared() && keybox.next("vault").is_none() && disk.text() == before);

        keybox.path = Some(disk.path());
        keybox.prepare("new").unwrap();
        let (text, keys) = (disk.text(), (keybox.key("vault"), keybox.next("vault")));
        keybox.path = gone;
        assert!(keybox.take_over().is_err() && keybox.give_up().is_err());
        assert_eq!((keybox.key("vault"), keybox.next("vault")), keys);
        assert_eq!(disk.text(), text);
    }

    #[test]
    fn a_damaged_file_is_neither_opened_nor_replaced() {
        let disk = Disk::new();
        disk.on(&[HOME]);
        let mut other: File = serde_json::from_str(&disk.text()).unwrap();
        other.key.as_mut().unwrap()[0] ^= 1;
        let newer = disk.text().replace("\"version\":1", "\"version\":3");
        for text in ["", "{", "{}", &newer, &serde_json::to_string(&other).unwrap()] {
            std::fs::write(disk.path(), text).unwrap();
            assert!(Keybox::on(&disk.path(), Ids::default()).is_err(), "{text}");
            assert_eq!(disk.text(), text);
        }
    }

    #[test]
    fn a_change_that_cannot_be_written_changes_nothing() {
        let disk = Disk::new();
        disk.on(&[HOME]).set_password("open sesame").unwrap();
        let before = disk.text();
        let mut keybox = disk.on(&[HOME]);
        keybox.path = Some(disk.0.path().join("gone/key"));
        assert!(keybox.announce("another").is_err());
        assert!(keybox.set_password("another").is_err());
        assert!(keybox.new_codes(mark).is_err());
        assert_eq!(keybox.state(), State { locked: false, readable: false, recoverable: true, codes: 0 });
        let mut moved = disk.on(&["elsewhere"]);
        moved.path = keybox.path.clone();
        assert!(moved.unlock("open sesame").is_err());
        assert!(locked(&moved), "the next start would not know of it");
        assert_eq!(disk.text(), before);
    }

    #[test]
    fn what_a_crash_left_of_a_write_is_cleared_away() {
        let disk = Disk::new();
        let left = disk.0.path().join(".key-x1y2z3");
        std::fs::write(&left, "a readable key").unwrap();
        disk.on(&[HOME]);
        assert!(!left.exists());
        assert_eq!(std::fs::read_dir(disk.0.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_on_the_server_reads_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let disk = Disk::new();
        disk.on(&[HOME]).set_password("open sesame").unwrap();
        assert_eq!(disk.path().metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }
}

//! A new key for everything in the data folder, for when somebody may know the
//! old password. A copy of the database with the new key takes the place of the
//! old one in a single step, and the receipts follow.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use axum::Json;
use axum::extract::{Extension, State};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::{App, DATABASE};
use crate::auth::{self, Caller, Refusal, Who};
use crate::disk::{Filler, sync_folder};
use crate::error::{Error, Result as Answer};
use crate::keybox::{self, Keybox};
use crate::secrets::{Vault, reseal};
use crate::{backups, db, receipts};

/// The database with the new key, until it takes over.
const COPY: &str = "cashcalibur.db.next";

#[derive(Deserialize)]
pub struct Passwords {
    password: String,
    /// The one that somebody else may know.
    old: String,
}

/// Has everything sealed with a new key, for which the app closes after the
/// answer. `renewed` tells later whether it came to that. A backup is made and
/// opened first, and this goes on if the caller hangs up.
pub async fn renew(State(app): State<App>, Extension(who): Extension<Who>, caller: Caller, Json(given): Json<Passwords>) -> Answer<Json<Value>, Refusal> {
    who.must_own()?;
    let turn = app.sign_in_turn.clone().lock_owned().await;
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        auth::must_be_fresh(&app, &caller)?;
        auth::must_know(&app, who.person, &given.password)?;
        if app.keybox.is_changing() {
            return Err(Error::Busy.into());
        }
        must_fit(&app)?;
        backups::secure(&app, &given.old)?;
        // The backup may lie on the same disk.
        must_fit(&app)?;
        app.keybox.prepare(&given.password)?;
        app.close();
        Ok(Json(json!({})))
    })
    .await?
}

/// Turns the work down where the disk has no room for it.
fn must_fit(app: &App) -> Answer {
    let dir = app.dir.as_ref().ok_or(Error::Invalid("no_data_folder"))?;
    let size = |file: PathBuf| file.metadata().map_or(0, |file| file.len());
    let receipts: u64 = std::fs::read_dir(app.folder(receipts::FOLDER)?)?.flatten().map(|file| size(file.path())).sum();
    // The copy grows by a journal, and the receipts are unpacked to prove the backup.
    let needed = size(dir.join(DATABASE)) * 5 / 2 + receipts;
    app.space(dir).map_or(Ok(()), |space| space.must_take(needed, Filler::Backup))
}

/// Ends what `swap` or a crash has left half done, with whichever key opens the
/// database. Comes before anything else opens it.
pub fn settle(dir: &Path, keybox: &Keybox) -> anyhow::Result<()> {
    if keybox.is_prepared() {
        let database = dir.join(DATABASE);
        let opens = |key: Option<[u8; 32]>| key.map_or(Ok(false), |key| db::opens(&database, &key));
        if opens(keybox.next(keybox::DATABASE))? {
            keybox.take_over()?;
            tracing::info!("The data has a new key");
        } else if opens(keybox.key(keybox::DATABASE))? {
            clear(dir)?;
            keybox.give_up()?;
            tracing::warn!("The data did not get a new key and keeps the one it had");
        } else {
            bail!("{} opens with neither of the two keys beside it", database.display());
        }
    }
    if let Some(older) = keybox.older(keybox::VAULT)
        && let Err(e) = finish(dir, keybox, older)
    {
        // Such a receipt still opens, and the next start tries again.
        tracing::error!("seal the receipts with the new key: {e:#}");
    }
    Ok(())
}

fn finish(dir: &Path, keybox: &Keybox, older: [u8; 32]) -> anyhow::Result<()> {
    let new = Vault::with(keybox.key(keybox::VAULT).context("the key is locked")?);
    receipts::seal_again(&dir.join(receipts::FOLDER), &Vault::with(older), &new)?;
    keybox.forget_older()
}

/// Puts a copy with the key that is ready in the place of the database, which
/// nobody else may have open. `settle` does the rest.
pub fn swap(dir: &Path, keybox: &Keybox) -> anyhow::Result<()> {
    let keys = |purpose| keybox.key(purpose).zip(keybox.next(purpose)).context("no other key is ready");
    let ((from, to), (old, new)) = (keys(keybox::DATABASE)?, keys(keybox::VAULT)?);
    let (path, next) = (dir.join(DATABASE), dir.join(COPY));
    clear(dir)?;
    let mut live = db::open(&path, &from)?;
    let copy = db::encrypted(&mut live, &next, &to)?;
    let tx = copy.unchecked_transaction()?;
    reseal(&tx, &Vault::with(old), &Vault::with(new))?;
    tx.commit()?;
    if rows(&live)? != rows(&copy)? {
        bail!("the copy does not have every row");
    }
    db::check(&copy)?;
    for db in [copy, live] {
        db.close().map_err(|(_, e)| e)?;
    }
    // SQLite would read a log of the old database into the new one.
    if let Some(log) = beside(&path).into_iter().find(|log| log.exists()) {
        bail!("{} is still in use", log.display());
    }
    OpenOptions::new().write(true).open(&next)?.sync_all()?;
    std::fs::rename(&next, &path)?;
    sync_folder(dir);
    Ok(())
}

/// How many rows each table has.
fn rows(db: &Connection) -> anyhow::Result<Vec<(i64, String)>> {
    let mut tables = db.prepare("SELECT name FROM main.sqlite_schema WHERE type = 'table' ORDER BY name")?;
    let names = tables.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
    let count = |name: &str| db.query_row(&format!("SELECT count(*) FROM main.\"{name}\""), [], |r| r.get(0));
    names.into_iter().map(|name| Ok((count(&name)?, name))).collect()
}

/// What SQLite keeps beside a database.
fn beside(path: &Path) -> [PathBuf; 3] {
    ["-wal", "-shm", "-journal"].map(|end| PathBuf::from(format!("{}{end}", path.display())))
}

/// Deletes an unfinished copy.
fn clear(dir: &Path) -> std::io::Result<()> {
    let copy = dir.join(COPY);
    for file in beside(&copy).into_iter().chain([copy]) {
        if file.exists() {
            std::fs::remove_file(file)?;
        }
    }
    Ok(())
}

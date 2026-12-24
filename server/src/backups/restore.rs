use std::fs::File;
use std::io::{BufReader, Read, copy, sink};
use std::path::Path;

use axum::Json;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use flate2::read::GzDecoder;
use rusqlite::backup::Backup;
use rusqlite::{Connection, OptionalExtension, params};
use tempfile::TempDir;

use super::file::{self, BROKEN, Key};
use super::pack::{DATABASE, KEY_FILE};
use super::{KEY, LAST, OWN, SETTINGS, blocking, staging};
use crate::app::App;
use crate::auth;
use crate::error::{Error, Result};
use crate::secrets::{Vault, reseal};
use crate::{db, receipts};

/// Replaces everything with what is in a backup. The answer holds a new
/// session where the backup brought a password with it.
pub async fn run(app: App, file: File, password: Option<String>, headers: &HeaderMap) -> Result<Response> {
    let _turn = app.sign_in_turn.lock().await;
    let session = auth::session(headers);
    let inner = app.clone();
    blocking(move || {
        let unpacked = unpack(&inner, file, password)?;
        let _files = inner.files.blocking_lock();
        put_in_place(&inner, unpacked, session)
    })
    .await?;
    receipts::tidy(&app).await?;
    let db = app.db();
    if auth::who(&db, headers)?.is_some() { Ok(Json(serde_json::json!({})).into_response()) } else { auth::enter(&db, 1, "") }
}

struct Unpacked {
    db: Connection,
    /// Seals the keys and tokens in it. None if there are none.
    vault: Option<Vault>,
    /// What opened the backup.
    key: Option<Key>,
    folder: TempDir,
}

fn unpack(app: &App, file: File, password: Option<String>) -> Result<Unpacked> {
    let mut file = BufReader::new(file);
    let (head, start) = file::head(&mut file)?;
    let mut own = false;
    let key = match &head.lock {
        None => None,
        Some(lock) => match app.vault.read::<Key>(&app.db(), KEY)?.filter(|k| k.fits(lock)) {
            Some(key) => {
                own = true;
                Some(key)
            }
            None => Some(Key::of(&password.ok_or(Error::Invalid("backup_locked"))?, lock)?),
        },
    };
    let body = file::body(file, head.lock.as_ref().zip(key.as_ref()), start).map_err(|e| if own { BROKEN } else { e })?;
    let folder = staging(app)?;
    extract(body, folder.path())?;
    let vault = if head.access { Some(Vault::open(&folder.path().join(KEY_FILE))?) } else { None };
    let db = checked(folder.path())?;
    Ok(Unpacked { db, vault, key, folder })
}

/// Writes out the files a backup has and no other.
fn extract(body: Box<dyn Read>, to: &Path) -> Result {
    std::fs::create_dir(to.join(receipts::FOLDER))?;
    let mut tar = tar::Archive::new(GzDecoder::new(body));
    for entry in tar.entries().map_err(|_| BROKEN)? {
        let mut entry = entry.map_err(|_| BROKEN)?;
        let name = String::from_utf8(entry.path_bytes().into_owned()).map_err(|_| BROKEN)?;
        let receipt = name.strip_prefix(receipts::FOLDER).and_then(|n| n.strip_prefix('/')).is_some_and(receipts::is_name);
        if !receipt && name != DATABASE && name != KEY_FILE {
            return Err(BROKEN);
        }
        copy(&mut entry, &mut File::create(to.join(name))?).map_err(|_| BROKEN)?;
    }
    // The checksum comes after what tar reads.
    copy(&mut tar.into_inner(), &mut sink()).map_err(|_| BROKEN)?;
    Ok(())
}

fn checked(folder: &Path) -> Result<Connection> {
    let path = folder.join(DATABASE);
    let db = if path.exists() { db::unpacked(&path).map_err(|_| BROKEN)? } else { return Err(BROKEN) };
    let sound = |sql: &str| db.query_row(sql, [], |r| r.get::<_, String>(0)).optional().map_err(|_| BROKEN);
    let whole = sound("PRAGMA integrity_check")?.as_deref() == Some("ok") && sound("PRAGMA foreign_key_check")?.is_none();
    if !whole || plan_of(&db)? != plan_of(&db::in_memory()?)? {
        return Err(BROKEN);
    }
    let mut read = db.prepare("SELECT receipt FROM booking WHERE receipt IS NOT NULL")?;
    let names = read.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
    if !names.iter().all(|n| receipts::is_name(n) && folder.join(receipts::FOLDER).join(n).exists()) {
        return Err(BROKEN);
    }
    drop(read);
    Ok(db)
}

fn plan_of(db: &Connection) -> Result<Vec<(String, Option<String>)>> {
    let mut read = db.prepare("SELECT name, sql FROM main.sqlite_schema ORDER BY name")?;
    Ok(read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
}

/// Prepares the unpacked database and then lets it take the place of the live
/// one in a single step, so a crash leaves either the old or the new.
fn put_in_place(app: &App, unpacked: Unpacked, session: Option<Vec<u8>>) -> Result {
    let Unpacked { db: mut new, vault, key, folder } = unpacked;
    let mut live = app.db();
    let tx = new.transaction()?;
    take_access(app, &live, &tx, vault.as_ref())?;
    keep_own(app, &live, &tx, key.as_ref())?;
    tx.execute_batch("DELETE FROM session; DELETE FROM invitation; DELETE FROM consent; DELETE FROM push;")?;
    if let Some(session) = session {
        let row = "SELECT token_hash, person_id, device, seen FROM session WHERE token_hash = ? AND person_id = 1";
        if let Some(row) = live.query_row(row, [session], |r| cells(r, 4)).optional()? {
            tx.execute("INSERT INTO session (token_hash, person_id, device, seen) VALUES (?, ?, ?, ?)", rusqlite::params_from_iter(row))?;
        }
    }
    let known: i64 = live.query_row("SELECT rev FROM clock", [], |r| r.get(0))?;
    let rev: i64 = tx.query_row("UPDATE clock SET rev = max(rev, ?) + 1 RETURNING rev", [known], |r| r.get(0))?;
    tx.execute("UPDATE person SET fresh_from = ?", [rev])?;
    tx.commit()?;

    let receipts = app.folder(receipts::FOLDER)?;
    for entry in std::fs::read_dir(folder.path().join(receipts::FOLDER))? {
        let entry = entry?;
        std::fs::rename(entry.path(), receipts.join(entry.file_name()))?;
    }
    Backup::new(&new, &mut live)?.step(-1)?;
    // Lets go of the file, which Windows would not delete otherwise.
    drop(new);
    app.announce(rev);
    Ok(())
}

fn cells(r: &rusqlite::Row, count: usize) -> rusqlite::Result<Vec<rusqlite::types::Value>> {
    (0..count).map(|i| r.get(i)).collect()
}

/// Seals the keys and bank access of the backup for this server. A backup
/// without them leaves those that are here.
fn take_access(app: &App, live: &Connection, new: &Connection, from: Option<&Vault>) -> Result {
    if let Some(from) = from {
        for (read, write) in [
            ("SELECT key, value FROM secret", "UPDATE secret SET value = ?2 WHERE key = ?1"),
            ("SELECT id, access FROM bank WHERE access IS NOT NULL", "UPDATE bank SET access = ?2 WHERE id = ?1"),
        ] {
            let mut read = new.prepare(read)?;
            let sealed = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(rusqlite::types::Value, Vec<u8>)>>>()?;
            for (key, sealed) in sealed {
                new.execute(write, params![key, reseal(from, &app.vault, &sealed).map_err(|_| BROKEN)?])?;
            }
        }
        return Ok(());
    }
    let mut secrets = live.prepare("SELECT key, value FROM secret")?;
    let mut rows = secrets.query([])?;
    while let Some(r) = rows.next()? {
        new.execute("INSERT OR REPLACE INTO secret VALUES (?, ?)", rusqlite::params_from_iter(cells(r, 2)?))?;
    }
    new.execute("UPDATE bank SET access = NULL, trouble = iif(way = 'address', trouble, 'access_missing')", [])?;
    let mut banks = live.prepare("SELECT access, valid_until, trouble, name, way FROM bank")?;
    let mut rows = banks.query([])?;
    while let Some(r) = rows.next()? {
        new.execute("UPDATE bank SET access = ?, valid_until = ?, trouble = ? WHERE name = ? AND way = ?", rusqlite::params_from_iter(cells(r, 5)?))?;
    }
    Ok(())
}

/// What belongs to this server and not to the data stays: the password, the
/// plan for backups and the keys only this server uses.
fn keep_own(app: &App, live: &Connection, new: &Connection, key: Option<&Key>) -> Result {
    for name in OWN {
        new.execute("DELETE FROM secret WHERE key = ?", [name])?;
        let here: Option<Vec<u8>> = live.query_row("SELECT value FROM secret WHERE key = ?", [name], |r| r.get(0)).optional()?;
        if let Some(here) = here {
            new.execute("INSERT INTO secret VALUES (?, ?)", params![name, here])?;
        }
    }
    for name in [SETTINGS, LAST] {
        let here: Option<String> = live.query_row("SELECT value FROM setting WHERE key = ?", [name], |r| r.get(0)).optional()?;
        if let Some(here) = here {
            new.execute("INSERT OR REPLACE INTO setting VALUES (?, ?)", params![name, here])?;
        }
    }
    let password: Option<String> = live.query_row("SELECT password FROM person WHERE owner", [], |r| r.get(0))?;
    match key {
        // The backup's own password, which its reader has just proven to know.
        Some(key) if password.is_none() => app.vault.write(new, KEY, key),
        _ => {
            new.execute("UPDATE person SET password = ? WHERE owner", [password])?;
            Ok(())
        }
    }
}

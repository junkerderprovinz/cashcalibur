use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;
use jiff::Timestamp;
use rusqlite::Connection;
use tar::{Builder, HeaderMode};

use super::file::{Key, Writer};
use super::{KEY, OWN, settings, staging};
use crate::app::App;
use crate::auth;
use crate::error::Result;
use crate::receipts;

pub const DATABASE: &str = "cointriumph.db";
pub const KEY_FILE: &str = "key";

/// Writes a backup and returns the revision it holds.
pub fn write(app: &App, out: impl Write, made: Timestamp) -> Result<i64> {
    let staging = staging(app)?;
    let copy = staging.path().join(DATABASE);
    let _files = app.files.blocking_lock();
    let (rev, key, access) = {
        let db = app.db();
        db.execute("VACUUM INTO ?", [copy.to_string_lossy()])?;
        let key: Option<Key> = if auth::password_set(&db)? { app.vault.read(&db, KEY)? } else { None };
        let access = key.is_some() && settings(&db)?.carry;
        (db.query_row("SELECT rev FROM clock", [], |r| r.get(0))?, key, access)
    };
    let folder = app.folder(receipts::FOLDER)?;
    let names = thin_out(&Connection::open(&copy)?, access, |name| folder.join(name).exists())?;

    let mut tar = Builder::new(GzEncoder::new(Writer::new(out, made, access, key.as_ref())?, Compression::default()));
    tar.mode(HeaderMode::Deterministic);
    tar.append_path_with_name(&copy, DATABASE)?;
    if access {
        tar.append_path_with_name(folder.with_file_name(KEY_FILE), KEY_FILE)?;
    }
    for name in names {
        tar.append_path_with_name(folder.join(&name), format!("{}/{name}", receipts::FOLDER))?;
    }
    tar.into_inner()?.finish()?.finish()?.flush()?;
    Ok(rev)
}

/// Takes out of the copy what only means something on this server, and the
/// access to other services unless it is to go along. Returns the names of the
/// receipts.
fn thin_out(copy: &Connection, access: bool, there: impl Fn(&str) -> bool) -> Result<Vec<String>> {
    copy.execute_batch("PRAGMA foreign_keys = 1; DELETE FROM session; DELETE FROM invitation; DELETE FROM consent; DELETE FROM push;")?;
    for key in OWN {
        copy.execute("DELETE FROM secret WHERE key = ?", [key])?;
    }
    if !access {
        copy.execute_batch("DELETE FROM secret; UPDATE bank SET access = NULL;")?;
    }
    let mut read = copy.prepare("SELECT receipt FROM booking WHERE receipt IS NOT NULL")?;
    let names: Vec<String> = read.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let (names, lost): (Vec<_>, Vec<_>) = names.into_iter().partition(|name| there(name));
    for name in lost {
        copy.execute("UPDATE booking SET receipt = NULL WHERE receipt = ?", [name])?;
    }
    // Deleted rows would otherwise stay readable in the file.
    copy.execute_batch("VACUUM")?;
    Ok(names)
}

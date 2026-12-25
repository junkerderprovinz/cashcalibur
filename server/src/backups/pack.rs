use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;
use jiff::Timestamp;
use rusqlite::Connection;
use tar::{Builder, Header};

use super::file::{Key, Writer};
use super::{KEY, OWN, settings};
use crate::app::{App, DATABASE, KEY_FILE};
use crate::auth;
use crate::error::Result;
use crate::{db, receipts};

/// Writes a backup and returns the revision it holds. What is readable on the
/// way stays in memory.
pub fn write(app: &App, out: impl Write, made: Timestamp) -> Result<i64> {
    let _files = app.files.blocking_lock();
    let (copy, rev, key, access) = {
        let mut db = app.db();
        let key: Option<Key> = if auth::password_set(&db)? { app.vault.read(&db, KEY)? } else { None };
        let access = key.is_some() && settings(&db)?.carry;
        (db::readable(&mut db)?, db.query_row("SELECT rev FROM clock", [], |r| r.get(0))?, key, access)
    };
    let folder = app.folder(receipts::FOLDER)?;
    let mut copy = db::of_bytes(&copy)?;
    let names = thin_out(&copy, access, |name| folder.join(name).exists())?;

    let mut tar = Builder::new(GzEncoder::new(Writer::new(out, made, access, key.as_ref())?, Compression::default()));
    add(&mut tar, DATABASE, &copy.serialize("main")?)?;
    if access {
        add(&mut tar, KEY_FILE, &app.vault.key)?;
    }
    for name in names {
        let receipt = app.vault.unseal_bytes(&std::fs::read(folder.join(&name))?, name.as_bytes())?;
        add(&mut tar, &format!("{}/{name}", receipts::FOLDER), &receipt)?;
    }
    tar.into_inner()?.finish()?.finish()?.flush()?;
    Ok(rev)
}

fn add(tar: &mut Builder<impl Write>, name: &str, bytes: &[u8]) -> Result {
    let mut head = Header::new_gnu();
    head.set_size(bytes.len() as u64);
    head.set_mode(0o600);
    Ok(tar.append_data(&mut head, name, bytes)?)
}

/// Takes out of the copy what only means something on this server, and the
/// access to other services unless it is to go along. Returns the names of the
/// receipts.
fn thin_out(copy: &Connection, access: bool, there: impl Fn(&str) -> bool) -> Result<Vec<String>> {
    copy.execute_batch(
        "PRAGMA foreign_keys = 1; DELETE FROM session; DELETE FROM invitation; DELETE FROM consent; DELETE FROM push;
         DELETE FROM second_factor; DELETE FROM recovery_code; DELETE FROM passkey;",
    )?;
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

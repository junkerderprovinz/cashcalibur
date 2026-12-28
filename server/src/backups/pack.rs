use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;
use jiff::Timestamp;
use rusqlite::Connection;
use tar::{Builder, Header};

use super::file::{Head, Key, Writer};
use super::{GUARDED, LOST, OPEN, OWN, settings};
use crate::app::{App, DATABASE, KEY_FILE};
use crate::error::Result;
use crate::ids::Id;
use crate::secrets::{Vault, random, reseal};
use crate::{db, receipts, settings as stored};

/// Writes a backup, sealed with the key if there is one, and returns the revision
/// it holds. What is readable on the way stays in memory. The caller holds
/// `App::files`.
pub fn write(app: &App, out: impl Write, made: Timestamp, key: Option<&Key>) -> Result<i64> {
    let (copy, rev, access) = {
        let mut db = app.db();
        let access = key.is_some() && settings(&db)?.carry;
        (db::readable(&mut db)?, db.query_row("SELECT rev FROM clock", [], |r| r.get(0))?, access)
    };
    let folder = app.folder(receipts::FOLDER)?;
    let mut copy = db::of_bytes(&copy)?;
    // The key of this server opens its receipts too, and a backup outlives the
    // password it was made with.
    let vault = Vault::with(random()?);
    if access {
        reseal(&copy, &app.vault, &vault)?;
    }
    thin_out(&copy, access)?;

    let mut tar = Builder::new(GzEncoder::new(Writer::new(out, Head::new(made, access), key)?, Compression::default()));
    if access {
        add(&mut tar, KEY_FILE, &vault.key)?;
    }
    let mut lost = vec![];
    for (booking, name) in named(&copy)? {
        let opened = std::fs::read(folder.join(&name)).map_err(Into::into).and_then(|sealed| app.vault.unseal_bytes(&sealed, name.as_bytes()));
        match opened {
            Ok(receipt) => add(&mut tar, &format!("{}/{name}", receipts::FOLDER), &receipt)?,
            Err(e) => {
                tracing::warn!("the backup goes without {}/{name}, the receipt of booking {}: {e:#}", receipts::FOLDER, booking.0);
                copy.execute("UPDATE booking SET receipt = NULL WHERE id = ?", [booking])?;
                lost.push(name);
            }
        }
    }
    // Deleted rows would otherwise stay readable in the file.
    copy.execute_batch("VACUUM")?;
    // Comes last, since it names only the receipts that could be read.
    add(&mut tar, DATABASE, &copy.serialize("main")?)?;
    tar.into_inner()?.finish()?.finish()?.flush()?;
    stored::write(&app.db(), LOST, &lost)?;
    Ok(rev)
}

fn named(db: &Connection) -> Result<Vec<(Id, String)>> {
    let mut read = db.prepare("SELECT id, receipt FROM booking WHERE receipt IS NOT NULL")?;
    Ok(read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
}

fn add(tar: &mut Builder<impl Write>, name: &str, bytes: &[u8]) -> Result {
    let mut head = Header::new_gnu();
    head.set_size(bytes.len() as u64);
    head.set_mode(0o600);
    Ok(tar.append_data(&mut head, name, bytes)?)
}

/// Takes out of the copy what only means something on this server, and the
/// access to other services unless it is to go along.
fn thin_out(copy: &Connection, access: bool) -> Result {
    let guarded =
        copy.prepare("SELECT person_id FROM second_factor ORDER BY person_id")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
    stored::write(copy, GUARDED, &guarded)?;
    copy.execute_batch(
        "PRAGMA foreign_keys = 1; DELETE FROM session; DELETE FROM invitation; DELETE FROM press; DELETE FROM consent; DELETE FROM push;
         DELETE FROM second_factor; DELETE FROM recovery_code; DELETE FROM passkey;",
    )?;
    for key in OWN {
        copy.execute("DELETE FROM secret WHERE key = ?", [key])?;
    }
    copy.execute("DELETE FROM setting WHERE key IN (?, ?)", [LOST, OPEN])?;
    if !access {
        copy.execute_batch("DELETE FROM secret; UPDATE bank SET access = NULL;")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::{Cursor, Read};

    use flate2::read::GzDecoder;
    use jiff::civil::date;
    use tempfile::TempDir;

    use super::super::{SETTINGS, Settings, file, lock_with};
    use super::*;

    #[test]
    fn the_key_in_a_backup_opens_nothing_on_the_server() {
        let folder = TempDir::new().unwrap();
        let app = App::open(folder.path(), || date(2026, 12, 22)).unwrap();
        let key = Key::new("ein langes Wort").unwrap();
        {
            let db = app.db();
            lock_with(&app, &db, Some(&key)).unwrap();
            app.vault.write(&db, "ki", &"sk-made-up").unwrap();
            stored::write(&db, SETTINGS, &Settings { carry: true, ..Settings::default() }).unwrap();
        }
        let mut backup = vec![];
        write(&app, &mut backup, Timestamp::now(), Some(&key)).unwrap();

        let mut backup = Cursor::new(backup);
        let (head, start) = file::head(&mut backup).unwrap();
        let body = file::body(backup, head.lock.as_ref().zip(Some(&key)), start).unwrap();
        let mut found = HashMap::new();
        for entry in tar::Archive::new(GzDecoder::new(body)).entries().unwrap() {
            let mut entry = entry.unwrap();
            let mut bytes = vec![];
            entry.read_to_end(&mut bytes).unwrap();
            found.insert(entry.path().unwrap().display().to_string(), bytes);
        }
        let packed = Vault::with(found[KEY_FILE].as_slice().try_into().unwrap());
        assert_eq!(packed.read::<String>(&db::of_bytes(&found[DATABASE]).unwrap(), "ki").unwrap().as_deref(), Some("sk-made-up"));
        let receipt = app.vault.seal_bytes(b"a photo", b"a.jpg").unwrap();
        assert!(packed.unseal_bytes(&receipt, b"a.jpg").is_err());
    }
}

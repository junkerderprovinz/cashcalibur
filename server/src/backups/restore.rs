use std::fs::File;
use std::io::{BufReader, Read, Write, copy, sink};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::Context;
use axum::Json;
use axum::http::header::SET_COOKIE;
use axum::response::{AppendHeaders, IntoResponse, Response};
use flate2::read::GzDecoder;
use jiff::ZonedDateTime;
use jiff::civil::Date;
use rusqlite::backup::Backup;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tempfile::TempDir;

use super::file::{self, BROKEN, Key};
use super::{GUARDED, KEY, LAST, OPEN, OWN, SETTINGS, blocking, key, lock_with, seal_kept, staging, store};
use crate::app::{App, DATABASE, KEY_FILE, scope};
use crate::auth::{self, Caller, Refusal, Who};
use crate::error::{Error, Result};
use crate::secrets::{Vault, reseal};
use crate::{bookings, db, goals, keybox, pot, rates, receipts, settings, state, undo, ways};

/// A real one takes seconds, a made up one could keep the server busy for good.
const LONGEST_CHECK: Duration = Duration::from_secs(300);
/// Leaves room to count on from, in the numbers of a browser too.
const HIGHEST: i64 = 1 << 52;
/// Never give a number twice, so they take nothing new after the highest there is.
const COUNTED: [&str; 6] = ["account", "booking", "common", "goal", "person", "settlement"];
const DAYS: [(&str, &str); 6] =
    [("account", "first_day"), ("account", "stated_day"), ("account", "typed_day"), ("booking", "day"), ("booking", "was_stated_day"), ("settlement", "day")];
/// What every state has in full, so that it has to fit into memory.
const SHOWN_WHOLE: [&str; 9] = ["account", "category", "contract", "goal", "holding", "loan", "project", "rule", "rule_word"];
const MOST_ROWS: usize = 50_000;

/// Replaces everything with what is in a backup, after a backup of what was here.
/// The answer names that one and whoever has lost a second factor, and signs the
/// owner in where a password came along. A backup whose database has more than
/// `database` bytes is turned down.
/// Goes on to the end even if the caller hangs up, since a password that has
/// arrived must not leave older backups readable.
pub async fn run(app: App, file: File, password: Option<String>, caller: Caller, database: u64) -> Result<Response, Refusal> {
    let turn = app.sign_in_turn.clone().lock_owned().await;
    tokio::spawn(async move {
        let _turn = turn;
        if !auth::is_in(&app, &caller) {
            return Err(Error::SignedOut.into());
        }
        Ok(replace(app, file, password, &caller, database).await?)
    })
    .await?
}

async fn replace(app: App, file: File, password: Option<String>, caller: &Caller, database: u64) -> Result<Response> {
    let session = caller.session();
    let inner = app.clone();
    let (taken, before, unguarded) = blocking(move || {
        let unpacked = unpack(&inner, file, password.as_deref(), database)?;
        let _files = inner.files.blocking_lock();
        // Without a password here the one of the backup comes along.
        let (key, taken) = if auth::password_set(&inner.db())? { (key(&inner)?, None) } else { (unpacked.key.clone(), password) };
        let taken = taken.filter(|_| key.is_some());
        let used = "SELECT EXISTS (SELECT 1 FROM category) OR EXISTS (SELECT 1 FROM account)";
        let used: bool = inner.db().query_row(used, [], |r| r.get(0))?;
        let before = if used { Some(keep_first(&inner, key.as_ref())?) } else { None };
        let coming = taken.as_ref().map(|password| inner.keybox.announce(password)).transpose()?;
        let done = put_in_place(&inner, unpacked, session);
        if let Some(coming) = coming.filter(|_| done.is_err())
            && let Err(e) = inner.keybox.withdraw(&coming)
        {
            tracing::error!("take the password of a backup off the key: {e:?}");
        }
        Ok((taken, before, done?))
    })
    .await?;
    if let Some(password) = &taken {
        keybox::password_used(&app, password).await;
        let app = app.clone();
        tokio::task::spawn_blocking(move || seal_kept(&app)).await?;
    }
    receipts::tidy(&app).await?;
    let cookies = if taken.is_some() { auth::enter(&app, &app.db(), 1, "password", caller)? } else { vec![] };
    Ok((AppendHeaders(cookies.into_iter().map(|c| (SET_COOKIE, c))), Json(serde_json::json!({ "before": before, "unguarded": unguarded }))).into_response())
}

/// Lets no older backup go for it, since that may be the next one to try.
pub fn keep_first(app: &App, key: Option<&Key>) -> Result<String> {
    let kept = store(app, ZonedDateTime::now().datetime(), key).map_err(|e| {
        tracing::error!("keep what a restore replaces: {e:?}");
        Error::Invalid("backup_before_failed")
    });
    Ok(kept?.0)
}

/// Fails unless everything in a backup of this server can be restored.
pub fn prove(app: &App, file: File) -> Result {
    unpack(app, file, None, u64::MAX).map(drop)
}

struct Unpacked {
    db: Connection,
    /// Seals the second factors in it, and the keys and tokens. None if there are
    /// none.
    vault: Option<Vault>,
    /// Whether keys and bank access are in it.
    access: bool,
    /// What opened the backup, where it brings the password for it as well.
    key: Option<Key>,
    folder: TempDir,
}

fn unpack(app: &App, file: File, password: Option<&str>, database: u64) -> Result<Unpacked> {
    // Far more than what a database of bookings can be pressed together.
    let largest = (64 << 20) + 50 * file.metadata()?.len();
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
            None => Some(Key::of(password.ok_or(Error::Invalid("backup_locked"))?, lock)?),
        },
    };
    let body = file::body(file, head.lock.as_ref().zip(key.as_ref()), start).map_err(|e| if own { BROKEN } else { e })?;
    let folder = staging(app)?;
    let found = extract(body, largest, database, &app.vault, folder.path())?;
    let vault = found.key.map(|key| Ok::<_, Error>(Vault::with(key.try_into().map_err(|_| BROKEN)?))).transpose()?;
    if head.access && vault.is_none() {
        return Err(BROKEN);
    }
    let db = checked(found.database.ok_or(BROKEN)?, folder.path(), app.today())?;
    // One sealed after it was made brings no password that its key could go with.
    let key = if auth::password_set(&db)? { key } else { None };
    Ok(Unpacked { db, vault, access: head.access, key, folder })
}

/// What a backup has besides receipts. The database is readable and stays in
/// memory.
#[derive(Default)]
struct Found {
    database: Option<Connection>,
    key: Option<Vec<u8>>,
}

/// Takes the files a backup has and no other, unless they come to more than
/// `largest` bytes or its database to more than `database`. Receipts are sealed
/// for this server on their way into the folder.
fn extract(body: Box<dyn Read>, largest: u64, database: u64, seal: &Vault, to: &Path) -> Result<Found> {
    let mut body = GzDecoder::new(body).take(largest);
    let done = read_out(&mut body, largest, database, seal, to);
    if body.limit() == 0 { Err(Error::Invalid("backup_too_large")) } else { done }
}

fn read_out(body: &mut impl Read, largest: u64, database: u64, seal: &Vault, to: &Path) -> Result<Found> {
    std::fs::create_dir(to.join(receipts::FOLDER))?;
    let mut found = Found::default();
    let mut tar = tar::Archive::new(body);
    // Raw, since tar would read a long name into memory whatever its length.
    for entry in tar.entries().map_err(|_| BROKEN)?.raw(true) {
        let mut entry = entry.map_err(|_| BROKEN)?;
        let name = String::from_utf8(entry.path_bytes().into_owned()).map_err(|_| BROKEN)?;
        let size = entry.size();
        if size > if name == DATABASE { largest } else { receipts::LARGEST as u64 } {
            return Err(Error::Invalid("backup_too_large"));
        }
        if name == DATABASE {
            if size > database {
                return Err(Error::Invalid("backup_too_large_to_send"));
            }
            if found.database.is_some() {
                return Err(BROKEN);
            }
            found.database = Some(db::read_in(&mut entry, size as usize).map_err(|_| BROKEN)?);
            continue;
        }
        let mut bytes = vec![];
        entry.read_to_end(&mut bytes).map_err(|_| BROKEN)?;
        match name.strip_prefix(receipts::FOLDER).and_then(|n| n.strip_prefix('/')) {
            Some(receipt) if receipts::is_name(receipt) => {
                let mut file = File::create(to.join(&name))?;
                file.write_all(&seal.seal_bytes(&bytes, receipt.as_bytes())?)?;
                file.sync_all()?;
            }
            None if name == KEY_FILE => found.key = Some(bytes),
            _ => return Err(BROKEN),
        }
    }
    // The checksum comes after what tar reads.
    copy(&mut tar.into_inner(), &mut sink()).map_err(|_| BROKEN)?;
    Ok(found)
}

fn checked(mut db: Connection, folder: &Path, today: Date) -> Result<Connection> {
    let end = Instant::now() + LONGEST_CHECK;
    db.progress_handler(100_000, Some(move || Instant::now() > end))?;
    let mut db = db::unpacked(db).map_err(broken)?;
    if !holds_together(&db, folder)? || !all_text_is_readable(&db)? {
        return Err(BROKEN);
    }
    can_be_used(&mut db, today).map_err(broken)?;
    db.progress_handler(0, None::<fn() -> bool>)?;
    Ok(db)
}

fn broken(why: impl std::fmt::Debug) -> Error {
    tracing::warn!("turn down a backup: {why:?}");
    BROKEN
}

fn holds_together(db: &Connection, folder: &Path) -> Result<bool> {
    let crowded: String = SHOWN_WHOLE.iter().map(|table| format!(" OR (SELECT count(*) FROM {table}) > {MOST_ROWS}")).collect();
    let dated: String = DAYS.iter().map(|(table, day)| format!(" OR EXISTS (SELECT 1 FROM {table} WHERE {day} IS NOT date({day}))")).collect();
    let spent: String = COUNTED.iter().map(|table| format!(" OR EXISTS (SELECT 1 FROM {table} WHERE id > ?1)")).collect();
    let odd = format!(
        "SELECT EXISTS (SELECT 1 FROM pragma_foreign_key_check)
             OR EXISTS (SELECT 1 FROM rule WHERE id NOT IN (SELECT rule_id FROM rule_word))
             OR (SELECT group_concat(id) FROM person WHERE owner) IS NOT '1'
             OR (SELECT count(*) FROM clock WHERE rev BETWEEN 1 AND ?1) <> 1 OR (SELECT count(*) FROM clock) <> 1
             OR EXISTS (SELECT 1 FROM person WHERE fresh_from > (SELECT rev FROM clock))
             OR EXISTS (SELECT 1 FROM sqlite_sequence WHERE seq > ?1)
             OR EXISTS (SELECT 1 FROM pref WHERE NOT json_valid(value))
             OR EXISTS (SELECT 1 FROM setting WHERE NOT json_valid(value)){dated}{spent}{crowded}"
    );
    if db.query_row(&odd, [HIGHEST], |r| r.get(0)).map_err(broken)? {
        return Ok(false);
    }
    let mut read = db.prepare("SELECT receipt FROM booking WHERE receipt IS NOT NULL")?;
    let names = read.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>().map_err(broken)?;
    Ok(names.iter().all(|n| receipts::is_name(n) && folder.join(receipts::FOLDER).join(n).exists()))
}

/// SQLite takes any bytes for a text.
fn all_text_is_readable(db: &Connection) -> Result<bool> {
    let mut tables = db.prepare("SELECT name FROM main.sqlite_schema WHERE type = 'table'")?;
    for table in tables.query_map([], |r| r.get::<_, String>(0))? {
        let mut read = db.prepare(&format!("SELECT * FROM main.{}", table?))?;
        let columns = read.column_count();
        let mut rows = read.query([])?;
        while let Some(r) = rows.next().map_err(broken)? {
            for i in 0..columns {
                if matches!(r.get_ref(i)?, ValueRef::Text(text) if std::str::from_utf8(text).is_err()) {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

/// Reads for everybody what the page shows, and does what follows every change.
fn can_be_used(db: &mut Connection, today: Date) -> Result {
    let rev = db.query_row("SELECT rev FROM clock", [], |r| r.get(0))?;
    let people = db.prepare("SELECT id FROM person")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
    for person in people {
        let who = Who::of(db, person)?;
        scope(db, &who)?;
        state::of(db, &who, rev, today)?;
        // One at a time, since there can be more than fit into memory.
        bookings::each_since(db, -1, drop)?;
    }
    rates::at_hand(db)?;
    let tx = db.transaction()?;
    pot::share_debits(&tx, today)
}

/// Prepares the unpacked database and then lets it take the place of the live
/// one in a single step, so a crash leaves either the old or the new.
fn put_in_place(app: &App, unpacked: Unpacked, session: Option<Vec<u8>>) -> Result<Vec<Unguarded>> {
    let Unpacked { db: mut new, vault, access, key, folder } = unpacked;
    let mut live = app.db();
    let row = "SELECT token_hash, person_id, via, created, seen, signed_at, address, agent FROM session WHERE token_hash = ? AND person_id = 1";
    let session = live.query_row(row, [session], |r| cells(r, 8)).optional()?;
    if session.is_none() && auth::password_set(&live)? {
        // The owner signed out while the backup was being read.
        return Err(Error::SignedOut);
    }
    let tx = new.transaction()?;
    if let Some(vault) = &vault {
        reseal(&tx, vault, &app.vault).map_err(|_| BROKEN)?;
    }
    if !access {
        keep_access(&live, &tx)?;
    }
    ways::start_over(app, &tx)?;
    let unguarded = keep_own(app, &live, &tx, key.as_ref())?;
    count_on(&live, &tx)?;
    tx.execute_batch("DELETE FROM session; DELETE FROM invitation; DELETE FROM consent; DELETE FROM push;")?;
    if let Some(session) = session {
        tx.execute("INSERT INTO session VALUES (?, ?, ?, ?, ?, ?, ?, ?)", rusqlite::params_from_iter(session))?;
    }
    let known: i64 = live.query_row("SELECT rev FROM clock", [], |r| r.get(0))?;
    let rev: i64 = tx.query_row("UPDATE clock SET rev = max(rev, ?) + 1 RETURNING rev", [known], |r| r.get(0))?;
    tx.execute("UPDATE person SET fresh_from = ?", [rev])?;
    settings::write(&tx, ways::RESTORED, &rev)?;
    tx.commit()?;

    let receipts = app.folder(receipts::FOLDER)?;
    for entry in std::fs::read_dir(folder.path().join(receipts::FOLDER))? {
        let entry = entry?;
        std::fs::rename(entry.path(), receipts.join(entry.file_name()))?;
    }
    let key = app.keybox.key(keybox::DATABASE).context("the key is locked")?;
    let new = db::encrypted(&mut new, &folder.path().join(DATABASE), &key)?;
    Backup::new(&new, &mut live)?.step(-1)?;
    // Lets go of the file, which Windows would not delete otherwise.
    drop(new);
    undo::forget_all(&live)?;
    app.announce(rev);
    Ok(unguarded)
}

/// A number that was given here must not come up again after a restore of an
/// older backup, or a later one would take what is new for what it holds.
fn count_on(live: &Connection, new: &Connection) -> Result {
    let mut read = live.prepare("SELECT name, seq FROM sqlite_sequence")?;
    let mut rows = read.query([])?;
    while let Some(r) = rows.next()? {
        let (table, last): (String, i64) = (r.get(0)?, r.get(1)?);
        if new.execute("UPDATE sqlite_sequence SET seq = max(seq, ?2) WHERE name = ?1", params![table, last])? == 0 {
            new.execute("INSERT INTO sqlite_sequence VALUES (?, ?)", params![table, last])?;
        }
    }
    Ok(())
}

fn cells(r: &rusqlite::Row, count: usize) -> rusqlite::Result<Vec<rusqlite::types::Value>> {
    (0..count).map(|i| r.get(i)).collect()
}

/// A backup without keys and bank access leaves those that are here, and the
/// assistant with its key, which must not go to the address of another.
fn keep_access(live: &Connection, new: &Connection) -> Result {
    let mut secrets = live.prepare("SELECT key, value FROM secret WHERE key NOT IN (?, ?, ?)")?;
    let mut rows = secrets.query(OWN)?;
    while let Some(r) = rows.next()? {
        new.execute("INSERT OR REPLACE INTO secret VALUES (?, ?)", rusqlite::params_from_iter(cells(r, 2)?))?;
    }
    if let Some(ki) = setting(live, "ki")? {
        new.execute("INSERT OR REPLACE INTO setting VALUES ('ki', ?)", [ki])?;
    }
    new.execute("UPDATE bank SET access = NULL, trouble = iif(way = 'address', trouble, 'access_missing')", [])?;
    let mut banks = live.prepare("SELECT access, valid_until, trouble, b.name, way, handle, owner FROM bank b JOIN person p ON p.id = b.holder")?;
    let mut rows = banks.query([])?;
    let same = "UPDATE bank SET access = ?1, valid_until = ?2, trouble = ?3
                WHERE name = ?4 AND way = ?5 AND holder = (SELECT id FROM person WHERE handle = ?6 OR owner AND ?7)";
    while let Some(r) = rows.next()? {
        new.execute(same, rusqlite::params_from_iter(cells(r, 7)?))?;
    }
    Ok(())
}

fn setting(db: &Connection, name: &str) -> Result<Option<String>> {
    Ok(db.query_row("SELECT value FROM setting WHERE key = ?", [name], |r| r.get(0)).optional()?)
}

/// What belongs to this server and not to the data stays: the passwords and all
/// that goes with them, the plan for backups and the keys only this server uses.
fn keep_own(app: &App, live: &Connection, new: &Connection, key: Option<&Key>) -> Result<Vec<Unguarded>> {
    let password: Option<String> = live.query_row("SELECT password FROM person WHERE owner", [], |r| r.get(0))?;
    // The backup's own password, which its reader has just proven to know.
    let brought = key.filter(|_| password.is_none());
    // The recovery codes that come along were written down with a key of theirs.
    for name in OWN.into_iter().filter(|name| brought.is_none() || *name != auth::RECOVERY_KEY) {
        new.execute("DELETE FROM secret WHERE key = ?", [name])?;
        let here: Option<Vec<u8>> = live.query_row("SELECT value FROM secret WHERE key = ?", [name], |r| r.get(0)).optional()?;
        if let Some(here) = here {
            new.execute("INSERT INTO secret VALUES (?, ?)", params![name, here])?;
        }
    }
    for name in [SETTINGS, LAST, OPEN, auth::ASK] {
        new.execute("DELETE FROM setting WHERE key = ?", [name])?;
        if let Some(here) = setting(live, name)? {
            new.execute("INSERT INTO setting VALUES (?, ?)", params![name, here])?;
        }
    }
    let guarded: Vec<i64> = settings::read(new, GUARDED)?.unwrap_or_default();
    new.execute("DELETE FROM setting WHERE key = ?", [GUARDED])?;
    match brought {
        Some(key) => {
            lock_with(app, new, Some(key))?;
            // Somebody was taken out here and must not come back in.
            if live.query_row("SELECT seq > (SELECT max(id) FROM person) FROM sqlite_sequence WHERE name = 'person'", [], |r| r.get(0))? {
                new.execute("UPDATE person SET password = NULL WHERE NOT owner", [])?;
            }
            take_factors(new)?;
            unguarded(new, &guarded)
        }
        None => {
            new.execute("UPDATE person SET password = ? WHERE owner", [password])?;
            keep_people(live, new)?;
            keep_factors(live, new)?;
            Ok(vec![])
        }
    }
}

/// Somebody who had a second factor and gets in with the password alone.
#[derive(Serialize)]
struct Unguarded {
    name: String,
    owner: bool,
}

fn unguarded(new: &Connection, guarded: &[i64]) -> Result<Vec<Unguarded>> {
    let sql = "SELECT name, owner FROM person WHERE password IS NOT NULL AND id IN (SELECT value FROM json_each(?))
                 AND id NOT IN (SELECT person_id FROM second_factor) ORDER BY id";
    let mut read = new.prepare(sql)?;
    let list = read.query_map([serde_json::to_string(guarded)?], |r| Ok(Unguarded { name: r.get(0)?, owner: r.get(1)? }))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Everybody signs in with the password of today, sees no account or goal that
/// is not shared with them any more, is only asked about what is still offered
/// to them or was let in since, and keeps the assistant away where they do now.
/// Whoever has no access here gets none back.
fn keep_people(live: &Connection, new: &Connection) -> Result {
    new.execute("UPDATE person SET password = NULL WHERE NOT owner", [])?;
    let sql = "SELECT handle, password, assisted, (SELECT json_group_array(account_id) FROM sees WHERE person_id = person.id),
                      (SELECT json_group_array(account_id) FROM offer WHERE person_id = person.id AND NOT declined),
                      (SELECT json_group_array(joint_id) FROM goal WHERE person_id = person.id AND joint_id IS NOT NULL) FROM person";
    let mut people = live.prepare(sql)?;
    let mut rows = people.query([])?;
    while let Some(r) = rows.next()? {
        let (handle, password, assisted, sees, offered, joint): (Vec<u8>, Option<String>, bool, String, String, String) =
            (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?);
        let back = "UPDATE person SET password = iif(owner, password, ?2), assisted = min(assisted, ?3) WHERE handle = ?1";
        new.execute(back, params![handle, password, assisted])?;
        new.execute(
            "DELETE FROM sees WHERE person_id = (SELECT id FROM person WHERE handle = ?) AND account_id NOT IN (SELECT value FROM json_each(?))",
            params![handle, sees],
        )?;
        new.execute(
            "DELETE FROM offer WHERE person_id = (SELECT id FROM person WHERE handle = ?) AND NOT declined
                AND account_id NOT IN (SELECT value FROM json_each(?) UNION SELECT value FROM json_each(?))",
            params![handle, sees, offered],
        )?;
        goals::keep_only(new, &handle, &joint)?;
    }
    goals::untie_unseen(new)
}

/// Second factors come along with everybody whose password does. Passkeys belong
/// to the address of the other server.
fn take_factors(new: &Connection) -> Result {
    for table in ["second_factor", "recovery_code"] {
        new.execute(&format!("DELETE FROM {table} WHERE person_id IN (SELECT id FROM person WHERE password IS NULL)"), [])?;
    }
    new.execute("DELETE FROM passkey", [])?;
    auth::use_up_codes(new)
}

/// Second factors and passkeys stay with everybody whose password did.
fn keep_factors(live: &Connection, new: &Connection) -> Result {
    new.execute_batch("DELETE FROM second_factor; DELETE FROM recovery_code; DELETE FROM passkey;")?;
    let mut people = live.prepare("SELECT id, password, handle FROM person WHERE password IS NOT NULL")?;
    let mut people = people.query([])?;
    while let Some(person) = people.next()? {
        let kept = new.execute("UPDATE person SET handle = ?3 WHERE id = ?1 AND password = ?2", rusqlite::params_from_iter(cells(person, 3)?))? > 0;
        for table in ["second_factor", "recovery_code", "passkey"].iter().filter(|_| kept) {
            let mut read = live.prepare(&format!("SELECT * FROM {table} WHERE person_id = ?"))?;
            let count = read.column_count();
            let insert = format!("INSERT INTO {table} VALUES ({})", vec!["?"; count].join(", "));
            let mut rows = read.query([person.get::<_, i64>(0)?])?;
            while let Some(row) = rows.next()? {
                new.execute(&insert, rusqlite::params_from_iter(cells(row, count)?))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn holding(sql: &str) -> Result<Connection> {
        let mut db = db::in_memory()?;
        db.pragma_update(None, "ignore_check_constraints", true)?;
        db.execute_batch(sql)?;
        checked(db::of_bytes(&db.serialize("main")?)?, TempDir::new()?.path(), date(2026, 12, 22))
    }

    #[test]
    fn rows_the_app_never_writes_are_not_taken_over() {
        let contract = |every: i32| format!("INSERT INTO contract (name, payee_key, amount, day, every, since) VALUES ('a', 'a', 1, 1, {every}, '2026-01')");
        assert!(holding(&contract(1)).is_ok());
        let nameless = "INSERT INTO category (id, name) VALUES (1, 'a'); INSERT INTO rule (category_id, by) VALUES (1, 'du')";
        for sql in [&contract(0), nameless, "UPDATE person SET owner = 0"] {
            assert_eq!(holding(sql).unwrap_err().code(), "backup_broken", "{sql}");
        }
    }
}

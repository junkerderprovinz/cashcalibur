//! Photos and papers of a purchase, as encrypted files under names nobody can
//! guess.

use std::collections::HashSet;
use std::fs::File;
use std::io::Write;

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use rusqlite::params;
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::app::App;
use crate::auth::{self, Caller, Who};
use crate::bookings;
use crate::commands::Answer;
use crate::disk::{Filler, sync_folder};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::secrets::{Vault, random};
use crate::state::Since;
use crate::undo;

pub const LARGEST: usize = 15 << 20;
pub const FOLDER: &str = "receipts";

/// The endings receipts are stored under, with their type for the browser.
const KINDS: [(&str, &str); 4] = [("jpg", "image/jpeg"), ("png", "image/png"), ("webp", "image/webp"), ("pdf", "application/pdf")];

/// Goes by the content, since a name or a type can claim anything.
fn ending(file: &[u8]) -> Option<&'static str> {
    match file {
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Some("png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'%', b'P', b'D', b'F', b'-', ..] => Some("pdf"),
        _ => None,
    }
}

/// Whether a name is one this module gives.
pub fn is_name(name: &str) -> bool {
    name.split_once('.').is_some_and(|(stem, ending)| {
        stem.len() == 32 && stem.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) && KINDS.iter().any(|(e, _)| *e == ending)
    })
}

pub async fn put(
    State(app): State<App>,
    Extension(who): Extension<Who>,
    caller: Caller,
    Path(id): Path<Id>,
    Query(known): Query<Since>,
    file: std::result::Result<Bytes, BytesRejection>,
) -> Result<Json<Answer>> {
    let file = file.map_err(|_| Error::Invalid("file_too_large"))?;
    if !auth::is_in(&app, &caller) {
        return Err(Error::SignedOut);
    }
    let ending = ending(&file).ok_or(Error::Invalid("receipt_unknown"))?;
    let name = format!("{}.{ending}", hex::encode(random::<16>()?));
    {
        let _files = app.files.lock().await;
        bookings::must_see(&*app.read(&who)?, id)?;
        let folder = app.folder(FOLDER)?;
        if let Some(space) = app.space(&folder) {
            space.must_take(file.len() as u64, Filler::of(&who))?;
        }
        let path = folder.join(&name);
        // The booking names it only once it would outlast a power cut.
        let kept = write(&path, &app.vault.seal_bytes(&file, name.as_bytes())?).await.and_then(|()| name_it(&app, &who, id, Some(&name)));
        if kept.is_err() {
            let _ = tokio::fs::remove_file(&path).await;
        }
        kept?;
    }
    tidy(&app).await?;
    Answer::new(&app, &who, known.since, Value::Null)
}

pub async fn remove(State(app): State<App>, Extension(who): Extension<Who>, Path(id): Path<Id>, Query(known): Query<Since>) -> Result<Json<Answer>> {
    let undo = name_it(&app, &who, id, None)?;
    tidy(&app).await?;
    Answer::undoable(&app, &who, known.since, Value::Null, undo)
}

async fn write(path: &std::path::Path, bytes: &[u8]) -> Result {
    let mut out = tokio::fs::File::create(path).await?;
    out.write_all(bytes).await?;
    out.sync_all().await?;
    Ok(())
}

fn name_it(app: &App, who: &Who, id: Id, name: Option<&str>) -> Result<Option<String>> {
    app.write(who, |db| {
        bookings::must_see(db, id)?;
        let undo = if name.is_none() { Some(undo::record(db, who)?) } else { None };
        db.execute("UPDATE booking SET receipt = ?1, guarantee = iif(?1 IS NULL, NULL, guarantee) WHERE id = ?2", params![name, id])?;
        Ok(undo)
    })
}

pub async fn show(State(app): State<App>, Extension(who): Extension<Who>, Path(id): Path<Id>) -> Result<Response> {
    let sql = "SELECT receipt FROM temp.seen_booking WHERE id = ? AND receipt IS NOT NULL";
    let name: String = app.read(&who)?.query_row(sql, [id], |r| r.get(0))?;
    let bytes = app.vault.unseal_bytes(&tokio::fs::read(app.folder(FOLDER)?.join(&name)).await?, name.as_bytes())?;
    let (_, kind) = KINDS.into_iter().find(|(e, _)| name.ends_with(e)).ok_or(Error::NotFound)?;
    let mut head = HeaderMap::new();
    head.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    head.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    head.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    // Browsers show a PDF with a viewer of their own, which a sandbox keeps out.
    if kind != "application/pdf" {
        head.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; sandbox"));
    }
    Ok((head, bytes).into_response())
}

/// Seals every file with another key. A crash leaves each of them with one of the
/// two, and what neither opens stays as it is.
pub fn seal_again(folder: &std::path::Path, from: &Vault, to: &Vault) -> anyhow::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    let new = folder.join("next");
    for entry in std::fs::read_dir(folder)?.collect::<std::io::Result<Vec<_>>>()? {
        let Some(name) = entry.file_name().to_str().filter(|name| is_name(name)).map(str::to_owned) else { continue };
        let sealed = std::fs::read(entry.path())?;
        if to.unseal_bytes(&sealed, name.as_bytes()).is_ok() {
            continue;
        }
        match from.unseal_bytes(&sealed, name.as_bytes()) {
            Ok(plain) => {
                let mut out = File::create(&new)?;
                out.write_all(&to.seal_bytes(&plain, name.as_bytes())?)?;
                out.sync_all()?;
                std::fs::rename(&new, entry.path())?;
            }
            Err(e) => tracing::warn!("{FOLDER}/{name} stays as it is: {e}"),
        }
    }
    // A crash may have left one behind that nothing has replaced since.
    if new.exists() {
        std::fs::remove_file(&new)?;
    }
    sync_folder(folder);
    Ok(())
}

/// Deletes the files that belong to no booking, whichever way it went, unless it
/// can still come back.
pub async fn tidy(app: &App) -> Result {
    if app.dir.is_none() {
        return Ok(());
    }
    let _files = app.files.lock().await;
    let used: HashSet<String> = {
        let db = app.db();
        undo::forget_old(&db)?;
        let mut read =
            db.prepare("SELECT receipt FROM booking WHERE receipt IS NOT NULL UNION SELECT receipt FROM temp.was_booking WHERE receipt IS NOT NULL")?;
        read.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    let mut files = tokio::fs::read_dir(app.folder(FOLDER)?).await?;
    while let Some(file) = files.next_entry().await? {
        let unused = file.file_name().to_str().is_some_and(|name| is_name(name) && !used.contains(name));
        if unused {
            tokio::fs::remove_file(file.path()).await?;
        }
    }
    Ok(())
}

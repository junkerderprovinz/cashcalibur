//! What a person gathers for their tax return, and the folder they download at
//! the end of the year.

use std::collections::HashMap;
use std::io::{self, BufWriter, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{Extension, Query, State};
use axum::http::header;
use axum::response::{AppendHeaders, IntoResponse, Response};
use futures_util::stream;
use jiff::ZonedDateTime;
use rusqlite::{Connection, params};
use serde::Deserialize;
use tokio::runtime::Handle;
use tokio::sync::{OwnedMutexGuard, mpsc};
use tokio::time::timeout;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::app::App;
use crate::auth::Who;
use crate::bookings;
use crate::error::{Error, Result};
use crate::export::{harmless, sheet};
use crate::ids::Id;
use crate::language::Language;
use crate::{names, receipts};

/// Windows gives up on paths beyond some length.
const LONGEST: usize = 60;
const CHUNK: usize = 64 << 10;
/// How long a download may stand still.
const PATIENCE: Duration = Duration::from_secs(30);

/// Packs one folder at a time for each person, since every one takes a thread.
#[derive(Default)]
pub struct Folders(Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>);

impl Folders {
    async fn turn(&self, person: i64) -> OwnedMutexGuard<()> {
        let turn = self.0.lock().unwrap_or_else(PoisonError::into_inner).entry(person).or_default().clone();
        turn.lock_owned().await
    }
}

/// Marks a category or a subcategory for this person. Changes nothing for a
/// client that does not say.
pub fn gather(db: &Connection, category: i64, on: Option<bool>) -> Result {
    match on {
        None => 0,
        Some(true) => db.execute("INSERT OR IGNORE INTO tax_category SELECT person_id, ? FROM temp.me", [category])?,
        Some(false) => db.execute("DELETE FROM tax_category WHERE category_id = ? AND person_id = (SELECT person_id FROM temp.me)", [category])?,
    };
    Ok(())
}

/// Says of a single booking whether it counts, whatever its category does. Money
/// that came back goes by its purchase.
pub fn mark(db: &Connection, id: Id, counts: Option<bool>) -> Result {
    bookings::must_see(db, id)?;
    if db.query_row("SELECT refund_of IS NOT NULL FROM booking WHERE id = ?", [id], |r| r.get(0))? {
        return Err(Error::Invalid("refund_follows"));
    }
    match counts {
        Some(counts) => db.execute(
            "INSERT INTO tax_booking SELECT person_id, ?, ? FROM temp.me WHERE true ON CONFLICT DO UPDATE SET counts = excluded.counts",
            params![id, counts],
        )?,
        None => db.execute("DELETE FROM tax_booking WHERE booking_id = ? AND person_id = (SELECT person_id FROM temp.me)", [id])?,
    };
    db.execute("UPDATE booking SET rev = (SELECT rev FROM clock) WHERE id = ?", [id])?;
    Ok(())
}

struct Entry {
    day: String,
    name: String,
    /// The part this person bears, while `whole` is what the receipt says.
    amount: i64,
    whole: i64,
    category: String,
    sub: String,
    account: String,
    note: String,
    /// The one of the whole purchase for a part without its own.
    receipt: Option<String>,
}

/// What counts in a year, category by category in their usual order.
fn entries(db: &Connection, year: i16) -> Result<Vec<Entry>> {
    let mut read = db.prepare(
        "SELECT b.day, b.name, b.amount + coalesce((SELECT amount FROM borne WHERE booking_id = b.id), 0), coalesce(b.split_sum, b.amount),
                coalesce(p.name, c.name, 'Ohne Kategorie'), iif(p.id IS NULL, '', c.name), a.name, coalesce(b.note, b.hint, ''),
                coalesce(b.receipt, (SELECT receipt FROM temp.seen_booking w WHERE w.split_of = b.split_of AND w.receipt IS NOT NULL ORDER BY w.id LIMIT 1))
         FROM temp.seen_booking b JOIN account a ON a.id = b.account_id
         LEFT JOIN category c ON c.id = b.category_id LEFT JOIN category p ON p.id = c.parent_id
         JOIN temp.seen_booking t ON t.id = coalesce((SELECT id FROM temp.seen_booking WHERE id = b.refund_of), b.id)
         LEFT JOIN category k ON k.id = t.category_id
         WHERE CAST(substr(b.day, 1, 4) AS INTEGER) = ?
           AND coalesce((SELECT counts FROM tax_booking WHERE booking_id = t.id AND person_id = (SELECT person_id FROM temp.me)),
                        NOT t.aside AND EXISTS (SELECT 1 FROM tax_category x WHERE x.person_id = (SELECT person_id FROM temp.me) AND x.category_id IN (k.id, k.parent_id)))
         ORDER BY c.id IS NULL, coalesce(p.position, c.position), coalesce(p.id, c.id), p.id IS NOT NULL, c.position, c.id, b.day, b.id",
    )?;
    let list = read.query_map([year], |r| {
        Ok(Entry {
            day: r.get(0)?,
            name: r.get(1)?,
            amount: r.get(2)?,
            whole: r.get(3)?,
            category: r.get(4)?,
            sub: r.get(5)?,
            account: r.get(6)?,
            note: r.get(7)?,
            receipt: r.get(8)?,
        })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

#[derive(Deserialize)]
pub struct Year {
    year: i16,
}

/// The list, the sums and the receipts of a year in one file. The receipts are
/// readable in it, so it goes out as it is made and never touches the disk.
pub async fn folder(State(app): State<App>, Extension(who): Extension<Who>, Query(Year { year }): Query<Year>, language: Language) -> Result<Response> {
    let turn = app.folders.turn(who.person).await;
    let entries = entries(&*app.read(&who)?, year)?;
    let (out, parts) = mpsc::channel(4);
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        let outlet = Outlet(out);
        if let Err(e) = pack(&app, &entries, language, &outlet).and_then(|()| Ok(outlet.send(None)?)) {
            tracing::warn!("the folder for the tax return broke off: {}", e.code());
        }
    });
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_owned()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename=\"cashcalibur-{}-{year}.zip\"", language.pick("tax", "steuer"))),
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
        (header::CONTENT_ENCODING, "identity".to_owned()),
    ];
    let body = stream::unfold(Some(parts), |parts| async move {
        let mut parts = parts?;
        match parts.recv().await {
            Some(part) => part.map(|part| (Ok(part), Some(parts))),
            // Ends the download as a failed one, since half a file looks whole.
            None => Some((Err(io::Error::from(io::ErrorKind::UnexpectedEof)), None)),
        }
    });
    Ok((AppendHeaders(headers), Body::from_stream(body)).into_response())
}

/// Hands on what is written to it to whoever downloads. Nothing comes after the
/// last part.
struct Outlet(mpsc::Sender<Option<Bytes>>);

impl Outlet {
    fn send(&self, part: Option<Bytes>) -> io::Result<()> {
        let sent = Handle::current().block_on(timeout(PATIENCE, self.0.send(part)));
        sent.map_err(|_| io::ErrorKind::TimedOut)?.map_err(|_| io::ErrorKind::BrokenPipe.into())
    }
}

impl Write for &Outlet {
    fn write(&mut self, part: &[u8]) -> io::Result<usize> {
        // A whole receipt at once would take a slow line longer than its patience.
        let part = &part[..part.len().min(CHUNK)];
        self.send(Some(Bytes::copy_from_slice(part)))?;
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn pack(app: &App, entries: &[Entry], language: Language, out: impl Write) -> Result {
    let now = ZonedDateTime::now();
    let at = zip::DateTime::from_date_and_time(
        now.year().try_into()?,
        now.month().try_into()?,
        now.day().try_into()?,
        now.hour().try_into()?,
        now.minute().try_into()?,
        now.second().try_into()?,
    )?;
    let options = SimpleFileOptions::default().last_modified_time(at);
    let mut zip = ZipWriter::new_stream(BufWriter::with_capacity(CHUNK, out));
    let folder = app.folder(receipts::FOLDER)?;
    let width = entries.len().to_string().len().max(3);
    let mut packed: HashMap<&str, String> = HashMap::new();
    let head = language.pick(
        ["No.", "Date", "Name", "Amount", "Full amount", "Category", "Subcategory", "Account", "Note", "Receipt"],
        ["Nr.", "Tag", "Name", "Betrag", "Ganzer Betrag", "Kategorie", "Unterkategorie", "Konto", "Notiz", "Beleg"],
    );
    let mut list = sheet(language, &head)?;
    for (nr, entry) in (1..).zip(entries) {
        let receipt = match entry.receipt.as_deref() {
            None => String::new(),
            Some(stored) => match packed.get(stored) {
                Some(name) => name.clone(),
                None => {
                    let opened = std::fs::read(folder.join(stored)).map_err(Into::into).and_then(|sealed| app.vault.unseal_bytes(&sealed, stored.as_bytes()));
                    let name = match opened {
                        Ok(bytes) => {
                            let ending = stored.rsplit('.').next().unwrap_or_default();
                            let name = format!("{nr:0width$} {} {}.{ending}", entry.day, plain(&entry.name, language));
                            // A photo does not get any smaller.
                            zip.start_file(format!("{}/{name}", language.pick("Receipts", "Belege")), options.compression_method(CompressionMethod::Stored))?;
                            zip.write_all(&bytes)?;
                            name
                        }
                        Err(e) => {
                            tracing::warn!("the folder for the tax return goes without {}/{stored}: {e:#}", receipts::FOLDER);
                            language.pick("unreadable", "nicht lesbar").to_owned()
                        }
                    };
                    packed.insert(stored, name.clone());
                    name
                }
            },
        };
        let text = |text: &str| harmless(text.to_owned());
        list.write_record([
            format!("{nr:0width$}"),
            entry.day.clone(),
            text(&entry.name),
            money(entry.amount, language),
            money(entry.whole, language),
            text(names::shown(&entry.category, language)),
            text(names::shown(&entry.sub, language)),
            text(&entry.account),
            text(&entry.note),
            receipt,
        ])?;
    }
    for (name, table) in [(language.pick("Transactions.csv", "Buchungen.csv"), list), (language.pick("Totals.csv", "Summen.csv"), sums(entries, language)?)] {
        zip.start_file(name, options)?;
        zip.write_all(&table.into_inner()?)?;
    }
    zip.finish()?.flush()?;
    Ok(())
}

/// The sum of every category, followed by those of its subcategories in a
/// column of their own, so nobody adds them up twice.
fn sums(entries: &[Entry], language: Language) -> Result<csv::Writer<Vec<u8>>> {
    let head = language.pick(["Category", "Subcategory", "Transactions", "Total", "Of which"], ["Kategorie", "Unterkategorie", "Buchungen", "Summe", "Davon"]);
    let mut out = sheet(language, &head)?;
    let sum = |list: &[Entry]| money(list.iter().map(|e| e.amount).sum(), language);
    let shown = |name: &str| harmless(names::shown(name, language).to_owned());
    for category in entries.chunk_by(|a, b| a.category == b.category) {
        let name = shown(&category[0].category);
        out.write_record([name.as_str(), "", &category.len().to_string(), &sum(category), ""])?;
        for sub in category.chunk_by(|a, b| a.sub == b.sub).filter(|sub| !sub[0].sub.is_empty()) {
            out.write_record([name.as_str(), &shown(&sub[0].sub), &sub.len().to_string(), "", &sum(sub)])?;
        }
    }
    Ok(out)
}

fn money(cents: i64, language: Language) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}{}{}{:02}", cents.abs() / 100, language.pick(".", ","), cents.abs() % 100)
}

/// A name every system takes for a file.
fn plain(name: &str, language: Language) -> String {
    let safe: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let words: String = safe.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST).collect();
    let words = words.trim_end_matches([' ', '.']);
    if words.is_empty() { language.pick("Receipt", "Beleg").to_owned() } else { words.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_one_that_every_system_takes() {
        assert_eq!(plain("  Maler: Müller/Söhne \"GmbH & Co.\" KG. ", Language::German), "Maler Müller Söhne GmbH & Co. KG");
        assert_eq!(plain("???", Language::German), "Beleg");
        assert_eq!(plain(&"Ä".repeat(200), Language::German).chars().count(), LONGEST);
    }

    #[test]
    fn money_keeps_its_sign_below_one() {
        assert_eq!([-5, 123456, 0].map(|cents| money(cents, Language::German)), ["-0,05", "1234,56", "0,00"]);
    }
}

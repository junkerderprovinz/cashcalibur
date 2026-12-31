use std::io;

use axum::body::{Body, Bytes};
use axum::extract::{Extension, State};
use axum::http::header;
use axum::response::{AppendHeaders, IntoResponse, Response};
use futures_util::{StreamExt, TryStreamExt, stream};
use rusqlite::params;

use crate::app::App;
use crate::auth::Who;
use crate::error::Result;
use crate::language::Language;
use crate::names;

/// How many bookings are read at once, so that others get their turn at the
/// database in between.
const ROWS: usize = 5000;

/// All bookings as a table.
pub async fn table(State(app): State<App>, Extension(who): Extension<Who>, language: Language) -> Result<Response> {
    let name = format!("cashcalibur-{}.csv", app.today());
    let head = language.pick(
        ["Date", "Name", "Amount", "Category", "Subcategory", "Account", "Note"],
        ["Tag", "Name", "Betrag", "Kategorie", "Unterkategorie", "Konto", "Notiz"],
    );
    let head = sheet(language, &head)?.into_inner()?;
    let first = Some(("9999-12-31".to_owned(), i64::MAX));
    let rows = stream::try_unfold(first, move |before| {
        let part = before.map(|before| rows(&app, &who, language, &before)).transpose();
        async move { part.map(|part| part.filter(|(bytes, _)| !bytes.is_empty())).map_err(|e| io::Error::other(e.code())) }
    });
    let body = Body::from_stream(stream::iter([Ok(head)]).chain(rows).map_ok(Bytes::from));
    let headers = [(header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\""))];
    Ok((AppendHeaders(headers), body).into_response())
}

type Place = (String, i64);

/// The rows after a day and a number, and where the ones after them begin.
fn rows(app: &App, who: &Who, language: Language, (day, id): &Place) -> Result<(Vec<u8>, Option<Place>)> {
    let db = app.read(who)?;
    let mut read = db.prepare(
        "SELECT b.day, b.name, replace(printf('%.2f', b.amount / 100.0), '.', ?), coalesce(p.name, c.name, ''), iif(p.id IS NULL, '', c.name), a.name,
                coalesce(b.note, b.hint, ''), b.id
         FROM temp.seen_booking b JOIN account a ON a.id = b.account_id
         LEFT JOIN category c ON c.id = b.category_id LEFT JOIN category p ON p.id = c.parent_id
         WHERE (b.day, b.id) < (?, ?) ORDER BY b.day DESC, b.id DESC LIMIT ?",
    )?;
    let mut out = writer(language, "");
    let mut rows = read.query(params![language.pick(".", ","), day, id, ROWS as i64])?;
    let (mut count, mut last) = (0, None);
    while let Some(r) = rows.next()? {
        let cell = |i: usize| {
            r.get::<_, String>(i).map(|text| match i {
                2 => text,
                3 | 4 => harmless(names::shown(&text, language).to_owned()),
                _ => harmless(text),
            })
        };
        out.write_record((0..7).map(cell).collect::<rusqlite::Result<Vec<_>>>()?)?;
        (count, last) = (count + 1, Some((r.get(0)?, r.get(7)?)));
    }
    Ok((out.into_inner()?, last.filter(|_| count == ROWS)))
}

/// Spreadsheets in countries with a decimal comma expect semicolons.
fn writer(language: Language, start: &str) -> csv::Writer<Vec<u8>> {
    csv::WriterBuilder::new().delimiter(language.pick(b',', b';')).from_writer(start.as_bytes().to_vec())
}

/// The beginning of a table that a spreadsheet opens with a double click.
pub fn sheet(language: Language, head: &[&str]) -> Result<csv::Writer<Vec<u8>>> {
    let mut out = writer(language, "\u{feff}");
    out.write_record(head)?;
    Ok(out)
}

/// A payee is a stranger's text, and a spreadsheet runs what starts like a
/// formula.
pub fn harmless(text: String) -> String {
    if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{text}") } else { text }
}

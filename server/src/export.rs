use axum::extract::{Extension, State};
use axum::http::header;
use axum::response::{AppendHeaders, IntoResponse, Response};

use crate::app::App;
use crate::auth::Who;
use crate::error::Result;

/// All bookings as a table.
pub async fn table(State(app): State<App>, Extension(who): Extension<Who>) -> Result<Response> {
    let db = app.read(&who)?;
    let mut read = db.prepare(
        "SELECT b.day, b.name, replace(printf('%.2f', b.amount / 100.0), '.', ','), coalesce(p.name, c.name, ''), iif(p.id IS NULL, '', c.name), a.name,
                coalesce(b.note, b.hint, '')
         FROM temp.seen_booking b JOIN account a ON a.id = b.account_id
         LEFT JOIN category c ON c.id = b.category_id LEFT JOIN category p ON p.id = c.parent_id
         ORDER BY b.day DESC, b.id DESC",
    )?;
    let mut out = sheet(&["Tag", "Name", "Betrag", "Kategorie", "Unterkategorie", "Konto", "Notiz"])?;
    let mut rows = read.query([])?;
    while let Some(r) = rows.next()? {
        let cell = |i: usize| r.get::<_, String>(i).map(|text| if i == 2 { text } else { harmless(text) });
        out.write_record((0..7).map(cell).collect::<rusqlite::Result<Vec<_>>>()?)?;
    }
    let name = format!("coinrealm-{}.csv", app.today());
    Ok(download("text/csv; charset=utf-8", &name, out.into_inner()?))
}

/// The beginning of a table that a German spreadsheet opens with a double click.
pub fn sheet(head: &[&str]) -> Result<csv::Writer<Vec<u8>>> {
    let mut out = csv::WriterBuilder::new().delimiter(b';').from_writer("\u{feff}".as_bytes().to_vec());
    out.write_record(head)?;
    Ok(out)
}

/// A payee is a stranger's text, and a spreadsheet runs what starts like a
/// formula.
pub fn harmless(text: String) -> String {
    if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{text}") } else { text }
}

fn download(kind: &str, name: &str, bytes: Vec<u8>) -> Response {
    let headers = [(header::CONTENT_TYPE, kind.to_owned()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\""))];
    (AppendHeaders(headers), bytes).into_response()
}

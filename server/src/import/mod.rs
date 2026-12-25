//! Reads account statements people download from their bank.

mod camt;
mod mt940;
mod node;
mod ofx;
pub mod qif;
mod table;

use std::collections::HashSet;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Extension, Query, State};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::accounts;
use crate::app::App;
use crate::auth::Who;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::intake::{self, Origin, Statement, Taken};
use crate::press::Press;
use table::{Columns, Unclear};

pub const LARGEST: usize = 20 << 20;

enum Read {
    Statements(Vec<Statement>),
    /// A table whose columns the user has to name.
    Unclear(Unclear),
}

fn read(bytes: &[u8], columns: Option<Columns>) -> Result<Read> {
    let text = decode(bytes);
    let statements = if text.contains("<OFX>") || text.contains("<ofx>") {
        ofx::read(&text)?
    } else if qif::begins(&text) {
        qif::read(&text)?
    } else if text.trim_start().starts_with('<') {
        camt::read(&text)?
    } else if text.contains(":61:") && text.contains(":20:") {
        mt940::read(&text)
    } else {
        return table::read(&text, columns);
    };
    // Some banks write a statement for every day.
    let accounts: HashSet<_> = statements.iter().map(|s| &s.iban).collect();
    if accounts.len() > accounts::TOO_MANY { Err(Error::Invalid("accounts_too_many")) } else { Ok(Read::Statements(statements)) }
}

/// Text in UTF-8 or what German banks used before it.
pub fn decode(bytes: &[u8]) -> String {
    match encoding_rs::Encoding::for_bom(bytes) {
        Some((encoding, _)) => encoding.decode(bytes).0.into_owned(),
        None => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_owned(),
            Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
        },
    }
}

#[derive(Serialize, Default)]
pub struct Look {
    count: usize,
    from: Option<Date>,
    to: Option<Date>,
    /// The account this statement belongs to, if its IBAN is known here.
    account: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unclear: Option<Unclear>,
}

#[derive(Deserialize)]
pub struct Options {
    account: Option<Id>,
    name: Option<String>,
    columns: Option<String>,
}

impl Options {
    fn columns(&self) -> Result<Option<Columns>> {
        self.columns.as_deref().map(Columns::parse).transpose()
    }
}

/// Says what is in a file without taking anything over.
pub async fn look(State(app): State<App>, Extension(who): Extension<Who>, Query(options): Query<Options>, file: Bytes) -> Result<Json<Look>> {
    let statements = match read(&file, options.columns()?)? {
        Read::Statements(list) => list,
        Read::Unclear(unclear) => return Ok(Json(Look { unclear: Some(unclear), ..Look::default() })),
    };
    let days = || statements.iter().flat_map(|s| s.entries.iter().map(|e| e.day));
    let db = app.read(&who)?;
    let account = statements.first().and_then(|s| s.iban.as_deref()).map(|iban| owner(&db, iban)).transpose()?.flatten();
    Ok(Json(Look { count: days().count(), from: days().min(), to: days().max(), account, unclear: None }))
}

#[derive(Serialize, Deserialize)]
pub struct Done {
    account: Id,
    #[serde(flatten)]
    taken: Taken,
}

pub async fn take(State(app): State<App>, Extension(who): Extension<Who>, press: Press, Query(options): Query<Options>, file: Bytes) -> Result<Json<Done>> {
    let Read::Statements(statements) = read(&file, options.columns()?)? else { return Err(Error::Invalid("columns_unknown")) };
    let done = press.count(&app, &who, |db| {
        let mut done: Option<Done> = None;
        for statement in &statements {
            let known = statement.iban.as_deref().map(|iban| owner(db, iban)).transpose()?.flatten();
            let first = options.account.or(done.as_ref().map(|d| d.account));
            let its: Option<String> = first.map(|id| db.query_row("SELECT iban FROM account WHERE id = ?", [id], |r| r.get(0))).transpose()?.flatten();
            // Several accounts can come in one file or one after the other, and
            // they must not run together.
            let another = first.is_some()
                && statement.iban.as_deref().is_some_and(|iban| statement.iban != statements[0].iban || its.is_some_and(|its| !same_account(&its, iban)));
            let account = match known.or(first.filter(|_| !another)) {
                Some(id) => id,
                None => {
                    who.must_own()?;
                    let number = statement.iban.as_deref();
                    let name = match first {
                        Some(first) => {
                            let name: String = db.query_row("SELECT name FROM account WHERE id = ?", [first], |r| r.get(0))?;
                            let number = number.unwrap_or_default();
                            format!("{name} {}", number.get(number.len().saturating_sub(4)..).unwrap_or(number))
                        }
                        None => options.name.clone().unwrap_or_default(),
                    };
                    accounts::add(db, &name, number)?
                }
            };
            accounts::must_see(db, account)?;
            // An IBAN also decides which transfers belong to an account.
            if known.is_none() && who.owner {
                db.execute("UPDATE account SET iban = coalesce(iban, ?) WHERE id = ?", (&statement.iban, account))?;
            }
            let taken = intake::take(db, account, statement, &Origin::File)?;
            let done = done.get_or_insert(Done { account, taken: Taken::default() });
            done.taken.added += taken.added;
            done.taken.known += taken.known;
        }
        done.ok_or(Error::Invalid("file_empty"))
    })?;
    Ok(Json(done))
}

fn owner(db: &Connection, iban: &str) -> Result<Option<Id>> {
    Ok(db.query_row("SELECT id FROM account WHERE iban = ? AND id IN temp.visible", [iban], |r| r.get(0)).optional()?)
}

/// Some formats only have the national number, which is a part of the IBAN.
fn same_account(a: &str, b: &str) -> bool {
    let holds = |long: &str, short: &str| long.contains(short.trim_start_matches('0'));
    holds(a, b) || holds(b, a)
}

/// Reads an amount in German or English notation as cents.
pub fn cents(text: &str) -> Option<i64> {
    let text: String = text.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '\u{2212}')).collect();
    let negative = text.contains(['-', '\u{2212}']);
    let text = text.trim_matches(['-', '\u{2212}']);
    let (whole, part) = match text.rfind(['.', ',']) {
        Some(i) if text.len() - i <= 3 => (&text[..i], &text[i + 1..]),
        _ => (text, ""),
    };
    let whole: String = whole.chars().filter(char::is_ascii_digit).collect();
    if whole.is_empty() && part.is_empty() {
        return None;
    }
    let value = whole.parse::<i64>().unwrap_or(0).checked_mul(100)? + format!("{part:0<2}").parse::<i64>().ok()?;
    Some(if negative { -value } else { value })
}

/// Reads an amount as services write it, where 1.234 is a little more than one.
pub fn decimal(text: &str) -> Option<i64> {
    text.trim().parse().ok().filter(|v: &f64| v.is_finite()).map(in_cents)
}

pub fn in_cents(value: f64) -> i64 {
    (value * 100.0).round() as i64
}

/// Some banks number their bookings anew every day or in every file. With the
/// day and the amount such a number still finds the same booking again.
pub fn safe_reference(number: &str, day: Date, amount: i64) -> String {
    format!("{number} {day} {amount}")
}

pub fn day(text: &str) -> Option<Date> {
    let text = text.trim();
    let text = text.split([' ', 'T']).next()?;
    ["%Y-%m-%d", "%d.%m.%y", "%d.%m.%Y", "%d/%m/%Y"].iter().find_map(|f| Date::strptime(f, text).ok())
}

pub fn iban(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let country = text.get(..2)?.chars().all(|c| c.is_ascii_uppercase());
    let rest = text.get(2..4)?.chars().all(|c| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_alphanumeric());
    (country && rest && (15..=34).contains(&text.len())).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_in_either_notation() {
        for (text, expected) in
            [("1.234,56 €", 123456), ("-1,234.56", -123456), ("12,5", 1250), ("1.234", 123400), ("46,82-", -4682), ("\u{2212}7", -700), ("0,05", 5)]
        {
            assert_eq!(cents(text), Some(expected), "{text}");
        }
        assert_eq!(cents("EUR"), None);
    }

    #[test]
    fn amounts_of_services_always_have_a_decimal_point() {
        for (text, expected) in [("1.234", 123), ("-1234.5", -123450), ("+7", 700), ("0.005", 1)] {
            assert_eq!(decimal(text), Some(expected), "{text}");
        }
        assert_eq!((decimal("1,5"), decimal("inf")), (None, None));
    }

    #[test]
    fn dates_in_every_usual_order() {
        let expected = Some(jiff::civil::date(2026, 12, 3));
        for text in ["2026-12-03", "03.12.2026", "03.12.26", "03/12/2026", "2026-12-03T10:00:00"] {
            assert_eq!(day(text), expected, "{text}");
        }
    }

    #[test]
    fn old_files_come_in_the_windows_encoding() {
        assert_eq!(decode(b"B\xe4ckerei"), "Bäckerei");
    }
}

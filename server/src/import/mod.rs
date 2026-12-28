//! Reads account statements people download from their bank.

mod camt;
pub mod dates;
mod mt940;
pub mod node;
mod ofx;
pub mod qif;
pub mod room;
mod table;

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Extension, Query, State};
use encoding_rs::{CoderResult, Encoding, WINDOWS_1252};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::accounts;
use crate::app::App;
use crate::auth::Who;
use crate::error::{Error, Result};
use crate::goals;
use crate::ids::Id;
use crate::intake::{self, Origin, Statement, Taken};
use crate::limits::{self, LONGEST_NAME, cut};
use crate::press::Press;
use crate::rates;
use crate::ways::converted;
use room::{MOST_DECODED, Room, too_large};
use table::{Columns, Unclear};

pub const LARGEST: usize = 20 << 20;

/// Statements that are left when those of one account are put together. Every
/// one goes through the bookings of its account.
const MOST_STATEMENTS: usize = 1000;

enum Read {
    Statements {
        list: Vec<Statement>,
        /// Lines of a table in which the day or the amount cannot be read, and
        /// bookings from a year nobody can mean.
        skipped: usize,
    },
    /// A table whose columns the user has to name.
    Unclear(Unclear),
}

type File = std::result::Result<Bytes, BytesRejection>;

fn read(file: File, columns: Option<Columns>) -> Result<Read> {
    let file = file.map_err(|_| too_large())?;
    let text = decode(&file, MOST_DECODED)?;
    let mut room = Room::default();
    let (mut list, mut skipped) = if text.contains("<OFX>") || text.contains("<ofx>") {
        (ofx::read(&text, &mut room)?, 0)
    } else if qif::begins(&text) {
        (qif::read(&text, &mut room)?, 0)
    } else if text.trim_start().starts_with('<') {
        (camt::read(&text, &mut room)?, 0)
    } else if text.contains(":61:") && text.contains(":20:") {
        (mt940::read(&text, &mut room)?, 0)
    } else {
        match table::read(&text, columns, &mut room)? {
            Read::Statements { list, skipped } => (list, skipped),
            unclear => return Ok(unclear),
        }
    };
    skipped += list.iter_mut().map(Statement::drop_odd_days).sum::<usize>();
    list.retain(|s| !s.entries.is_empty());
    if list.is_empty() {
        return Err(Error::Invalid("file_empty"));
    }
    for currency in list.iter_mut().filter_map(|s| s.currency.as_mut()) {
        *currency = rates::code(currency).ok_or(Error::Invalid("currency_unknown"))?;
    }
    if list.iter().map(called).collect::<BTreeSet<_>>().len() > accounts::TOO_MANY {
        return Err(Error::Invalid("accounts_too_many"));
    }
    Ok(Read::Statements { list: together(list)?, skipped })
}

/// Some banks write a statement for every day. Those of one account become a
/// single one as long as their days do not overlap, since two that do may both
/// have the same booking.
fn together(list: Vec<Statement>) -> Result<Vec<Statement>> {
    type Called = (Option<String>, Option<String>, Option<String>);
    let mut joined: Vec<(Statement, Date, Date)> = vec![];
    let mut of: HashMap<Called, Vec<usize>> = HashMap::new();
    for statement in list {
        let days = || statement.entries.iter().map(|e| e.day);
        let (Some(first), Some(last)) = (days().min(), days().max()) else { continue };
        let same = of.entry((statement.iban.clone(), statement.title.clone(), statement.currency.clone())).or_default();
        match same.iter().find(|at| last < joined[**at].1 || joined[**at].2 < first) {
            Some(at) => {
                let (whole, from, to) = &mut joined[*at];
                (*from, *to) = (first.min(*from), last.max(*to));
                whole.balance = whole.balance.into_iter().chain(statement.balance).max_by_key(|b| b.0);
                whole.entries.extend(statement.entries);
            }
            None if joined.len() == MOST_STATEMENTS => return Err(too_large()),
            None => {
                same.push(joined.len());
                joined.push((statement, first, last));
            }
        }
    }
    Ok(joined.into_iter().map(|(statement, ..)| statement).collect())
}

/// What tells the accounts in one file apart.
fn called(statement: &Statement) -> Option<&str> {
    statement.iban.as_deref().or(statement.title.as_deref())
}

/// Text in UTF-8 or what German banks used before it, up to a size in UTF-8.
pub fn decode(bytes: &[u8], most: usize) -> Result<Cow<'_, str>> {
    let encoding = match (Encoding::for_bom(bytes), std::str::from_utf8(bytes)) {
        (Some((encoding, _)), _) => encoding,
        (None, Ok(text)) if text.len() > most => return Err(too_large()),
        (None, Ok(text)) => return Ok(text.into()),
        (None, Err(_)) => WINDOWS_1252,
    };
    let mut decoder = encoding.new_decoder_with_bom_removal();
    let needed = decoder.max_utf8_buffer_length(bytes.len()).unwrap_or(most);
    let mut text = String::with_capacity(needed.min(most));
    match decoder.decode_to_string(bytes, &mut text, true).0 {
        CoderResult::InputEmpty => Ok(text.into()),
        CoderResult::OutputFull => Err(too_large()),
    }
}

#[derive(Serialize, Default)]
pub struct Look {
    count: usize,
    from: Option<Date>,
    to: Option<Date>,
    skipped: usize,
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
pub async fn look(State(app): State<App>, Extension(who): Extension<Who>, Query(options): Query<Options>, file: File) -> Result<Json<Look>> {
    let columns = options.columns()?;
    let (read, _rest) = app.load.unpack(&who, move || read(file, columns)).await?;
    let (list, skipped) = match read {
        Read::Statements { list, skipped } => (list, skipped),
        Read::Unclear(unclear) => return Ok(Json(Look { unclear: Some(unclear), ..Look::default() })),
    };
    let days = || list.iter().flat_map(|s| s.entries.iter().map(|e| e.day));
    let db = app.read(&who)?;
    let account = list.first().and_then(|s| s.iban.as_deref()).map(|iban| owner(&db, iban, options.account)).transpose()?.flatten();
    Ok(Json(Look { count: days().count(), from: days().min(), to: days().max(), skipped, account, unclear: None }))
}

#[derive(Serialize, Deserialize)]
pub struct Done {
    account: Id,
    #[serde(flatten)]
    taken: Taken,
}

pub async fn take(State(app): State<App>, Extension(who): Extension<Who>, press: Press, Query(options): Query<Options>, file: File) -> Result<Json<Done>> {
    let columns = options.columns()?;
    let (read, _rest) = app.load.unpack(&who, move || read(file, columns)).await?;
    let Read::Statements { list, .. } = read else { return Err(Error::Invalid("columns_unknown")) };
    have_rates(&app, &list).await?;
    let done = press.count(&app, &who, |db| {
        if let Some(account) = options.account {
            accounts::must_see(db, account)?;
        }
        let leading = called(&list[0]).map(str::to_owned);
        let mut done: Option<Done> = None;
        let before = goals::Before::of(db)?;
        for statement in list {
            let first = options.account.or(done.as_ref().map(|d| d.account));
            let by_iban = statement.iban.as_deref().map(|iban| owner(db, iban, options.account)).transpose()?.flatten();
            let known = match (by_iban, first, &statement.title) {
                (None, Some(first), Some(title)) => went_to(db, first, title)?,
                _ => by_iban,
            };
            let its: Option<String> = first.map(|id| db.query_row("SELECT iban FROM account WHERE id = ?", [id], |r| r.get(0))).transpose()?.flatten();
            let elsewhere = its.zip(statement.iban.as_deref()).is_some_and(|(its, iban)| !same_account(&its, iban));
            // Several accounts can come in one file or one after the other, and
            // they must not run together.
            let own = called(&statement);
            let another = first.is_some() && (elsewhere || own.is_some() && own != leading.as_deref());
            let account = known.or(first.filter(|_| !another));
            let currency = match &statement.currency {
                Some(currency) => currency.clone(),
                None => usual_currency(db, account)?,
            };
            let account = match account {
                Some(id) => id,
                None => {
                    let name = match first {
                        Some(first) => {
                            let name: String = db.query_row("SELECT name FROM account WHERE id = ?", [first], |r| r.get(0))?;
                            let ending = statement.iban.as_deref().map(ending).or(statement.title.as_deref()).unwrap_or_default();
                            format!("{} {ending}", cut(&name, LONGEST_NAME.saturating_sub(ending.chars().count() + 1)))
                        }
                        None => limits::name(options.name.as_deref().unwrap_or_default())?.to_owned(),
                    };
                    rates::settle(db, [currency.as_str()].into_iter())?;
                    let id = accounts::add(db, &name, statement.iban.as_deref())?;
                    db.execute("UPDATE account SET currency = ? WHERE id = ?", params![currency, id])?;
                    id
                }
            };
            accounts::bring_back(db, account)?;
            // An IBAN also decides which transfers belong to an account, so only
            // whoever holds it can give it one.
            if by_iban.is_none() {
                let sql = "UPDATE account SET iban = coalesce(iban, ?) WHERE id = ? AND holder = (SELECT person_id FROM temp.me)";
                db.execute(sql, (&statement.iban, account))?;
            }
            if let Some(title) = &statement.title {
                let sql = "INSERT OR IGNORE INTO moved_in SELECT person_id, ?, ?, ? FROM temp.me";
                db.execute(sql, params![source(first.unwrap_or(account)), title, account])?;
            }
            let taken = intake::enter(db, account, &converted(statement, &currency, rates::factor(db, &currency)?), &Origin::File)?;
            let done = done.get_or_insert(Done { account, taken: Taken::default() });
            done.taken.added += taken.added;
            done.taken.known += taken.known;
            done.taken.fresh.extend(taken.fresh);
            done.taken.feeding.extend(taken.feeding);
        }
        let done = done.ok_or(Error::Invalid("file_empty"))?;
        intake::finish(db, &before, &done.taken)?;
        Ok(done)
    })?;
    Ok(Json(done))
}

/// Fetches the rates if a file is not all in the main currency.
async fn have_rates(app: &App, list: &[Statement]) -> Result {
    let mut used: BTreeSet<String> = list.iter().filter_map(|s| s.currency.clone()).collect();
    {
        let db = app.db();
        // The first account decides what the main currency is.
        if rates::settled(&db)? {
            used.insert(rates::main(&db)?);
        }
    }
    if used.len() > 1 {
        rates::refresh(app, &used.iter().map(String::as_str).collect::<Vec<_>>()).await?;
    }
    Ok(())
}

/// The currency of a file that names none. What an account is kept in is only
/// sure where foreign money has come in before.
fn usual_currency(db: &Connection, account: Option<Id>) -> Result<String> {
    let sql = "SELECT currency FROM account WHERE id = ?1 AND EXISTS (SELECT 1 FROM booking WHERE account_id = ?1 AND raw IS NOT NULL)";
    db.query_row(sql, [account], |r| r.get(0)).optional()?.map_or_else(|| rates::main(db), Ok)
}

/// The last four characters of an account number.
fn ending(number: &str) -> &str {
    number.get(number.len().saturating_sub(4)..).unwrap_or(number)
}

/// Accounts that a file only names are remembered beside its first one.
fn source(first: Id) -> String {
    format!("file {}", first.0)
}

fn went_to(db: &Connection, first: Id, title: &str) -> Result<Option<Id>> {
    let sql = "SELECT account_id FROM moved_in WHERE source = ? AND name = ? AND account_id IN temp.visible AND person_id = (SELECT person_id FROM temp.me)";
    Ok(db.query_row(sql, params![source(first), title], |r| r.get(0)).optional()?)
}

/// The account with this number. Anybody can share one under any IBAN, so that
/// of somebody else only counts if it is the one the user has chosen.
fn owner(db: &Connection, iban: &str, chosen: Option<Id>) -> Result<Option<Id>> {
    let sql = "SELECT id FROM account WHERE iban = ?1 AND id IN temp.visible AND (id IS ?2 OR holder = (SELECT person_id FROM temp.me)) ORDER BY id IS NOT ?2 LIMIT 1";
    Ok(db.query_row(sql, params![iban, chosen], |r| r.get(0)).optional()?)
}

/// Some formats only have the national number, which is a part of the IBAN.
fn same_account(a: &str, b: &str) -> bool {
    let holds = |long: &str, short: &str| long.contains(short.trim_start_matches('0'));
    holds(a, b) || holds(b, a)
}

/// Reads an amount in German or English notation as cents. A currency may stand
/// before or behind it, but not other text.
pub fn cents(text: &str) -> Option<i64> {
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    if letters > "Euro".len() || text.trim().trim_matches(char::is_alphabetic).contains(char::is_alphabetic) {
        return None;
    }
    let sign = |c| if matches!(c, '\u{2212}' | '\u{2013}') { '-' } else { c };
    let text: String = text.chars().map(sign).filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
    // In `12,-` the dash stands for the cents.
    let text = text.trim_end_matches('-').strip_suffix(['.', ',']).unwrap_or(&text);
    let negative = text.contains('-');
    let text = text.trim_matches('-');
    let (whole, part) = match text.rfind(['.', ',']) {
        Some(i) if !groups(&text[..i], &text[i..]) => (&text[..i], &text[i + 1..]),
        _ => (text, ""),
    };
    let whole: String = whole.chars().filter(char::is_ascii_digit).collect();
    if whole.is_empty() && part.is_empty() {
        return None;
    }
    let (part, rest) = part.split_at(part.len().min(2));
    let value = whole.parse::<i64>().unwrap_or(0).checked_mul(100)? + format!("{part:0<2}").parse::<i64>().ok()? + i64::from(rest >= "5");
    Some(if negative { -value } else { value })
}

/// Whether the last mark in a number only sets thousands apart.
fn groups(before: &str, from: &str) -> bool {
    let (mark, digits) = from.split_at(1);
    if before.contains(mark) {
        return digits.len() > 2;
    }
    digits.len() == 3 && (1..=3).contains(&before.len()) && !before.starts_with('0')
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

/// The number of an account, which is an IBAN almost everywhere.
fn account(number: &str) -> String {
    iban(number).unwrap_or_else(|| number.to_owned())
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
    fn a_statement_for_every_day_is_one_for_all_of_them() {
        let entry = |day| crate::intake::Entry { day, ..Default::default() };
        let of = |days: &[i32]| {
            let entries: Vec<_> = days.iter().map(|d| entry(crate::calendar::days_later(Date::constant(2016, 1, 1), *d))).collect();
            Statement { balance: entries.last().map(|e| (e.day, e.day.year().into())), entries, ..Statement::default() }
        };
        let list = together((0..3000).map(|day| of(&[day])).collect()).unwrap();
        assert_eq!((list.len(), list[0].entries.len(), list[0].balance), (1, 3000, Some((Date::constant(2024, 3, 18), 2024))));

        let list = together(vec![of(&[1, 4]), of(&[3, 5]), of(&[7])]).unwrap();
        assert_eq!(list.iter().map(|s| s.entries.len()).collect::<Vec<_>>(), [3, 2]);
        assert!(matches!(together((0..=MOST_STATEMENTS).map(|_| of(&[1])).collect()), Err(Error::Invalid("file_too_large"))));
    }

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
    fn a_dash_in_place_of_the_cents_is_no_sign() {
        for (text, expected) in [("2.000,- €", 200000), ("12,--", 1200), ("12.\u{2013}", 1200), ("-12,- €", -1200)] {
            assert_eq!(cents(text), Some(expected), "{text}");
        }
    }

    #[test]
    fn three_digits_behind_the_only_mark_are_thousands_and_any_other_number_decimals() {
        for (text, expected) in [("-12.340000", -1234), ("12.3456", 1235), ("0.125", 13), ("1234.565", 123457), ("1.234.567", 123456700), ("1.234,567", 123457)]
        {
            assert_eq!(cents(text), Some(expected), "{text}");
        }
    }

    #[test]
    fn only_a_currency_may_stand_beside_an_amount() {
        for (text, expected) in [("CHF 12.50", Some(1250)), ("12,50 Euro", Some(1250)), ("PARKHAUS 4 MUENCHEN 0815", None), ("5 von 8", None)] {
            assert_eq!(cents(text), expected, "{text}");
        }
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
        assert_eq!(decode(b"B\xe4ckerei", 100).unwrap(), "Bäckerei");
    }
}

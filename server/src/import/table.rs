use serde::Serialize;

use super::{Read, cents, day, iban};
use crate::error::{Error, Result};
use crate::intake::{Entry, Statement};
use crate::payee::words;

const DAY: &[&str] = &["buchungstag", "buchungsdatum", "booking date", "buchung", "datum", "date"];
const AMOUNT: &[&str] = &["betrag", "umsatz in", "umsatz", "amount"];
const PAYEE: &[&str] =
    &["name zahlungsbeteiligter", "beguenstigter", "begünstigter", "auftraggeber", "empfänger", "empfaenger", "partner name", "payee", "name"];
const PAID_TO: &[&str] = &["zahlungsempfänger"];
const PAID_BY: &[&str] = &["zahlungspflichtige"];
const PURPOSE: &[&str] = &["verwendungszweck", "payment reference", "buchungstext", "beschreibung", "description", "reference", "text"];
const OTHER_IBAN: &[&str] = &["iban zahlungsbeteiligter", "kontonummer iban", "partner iban", "iban"];
const OWN_IBAN: &[&str] = &["iban auftragskonto", "auftragskonto"];
const BALANCE: &[&str] = &["saldo", "balance"];
const STATE: &[&str] = &["status", "info"];
const CURRENCY: &[&str] = &["währung", "waehrung", "currency"];

#[derive(Serialize)]
pub struct Unclear {
    columns: Vec<String>,
    sample: Vec<Vec<String>>,
}

#[derive(Default)]
pub struct Columns {
    day: usize,
    amount: usize,
    payee: Option<usize>,
    paid_to: Option<usize>,
    paid_by: Option<usize>,
    purpose: Option<usize>,
    iban: Option<usize>,
    own_iban: Option<usize>,
    balance: Option<usize>,
    state: Option<usize>,
    currency: Option<usize>,
}

impl Columns {
    /// Day, amount, payee and purpose as the user picked them, as in `0,4,2,`.
    pub fn parse(text: &str) -> Result<Columns> {
        let mut picked = text.split(',').map(|n| n.parse().ok());
        let (Some(day), Some(amount)) = (picked.next().flatten(), picked.next().flatten()) else {
            return Err(Error::Invalid("columns_unknown"));
        };
        Ok(Columns { day, amount, payee: picked.next().flatten(), purpose: picked.next().flatten(), ..Columns::default() })
    }

    fn of(header: &[String]) -> Option<Columns> {
        let names: Vec<String> = header.iter().map(|h| words(h).join(" ")).collect();
        let find = |wanted: &[&str]| wanted.iter().find_map(|w| names.iter().position(|n| n.starts_with(w)));
        let own_iban = find(OWN_IBAN);
        Some(Columns {
            day: find(DAY)?,
            amount: find(AMOUNT)?,
            payee: find(PAYEE),
            paid_to: find(PAID_TO),
            paid_by: find(PAID_BY),
            purpose: find(PURPOSE),
            iban: find(OTHER_IBAN).filter(|i| Some(*i) != own_iban),
            own_iban,
            balance: find(BALANCE),
            state: find(STATE),
            currency: find(CURRENCY),
        })
    }
}

pub fn read(text: &str, picked: Option<Columns>) -> Result<Read> {
    let tables = b";,\t".map(|d| rows(text, d));
    if picked.is_none() {
        for rows in &tables {
            let header = rows.iter().take(30).enumerate().find_map(|(i, r)| Some((i, Columns::of(r)?)));
            if let Some((i, columns)) = header {
                return Ok(Read::Statements(vec![statement(&rows[..i], &rows[i + 1..], &columns)?]));
            }
        }
    }
    let widest = tables.into_iter().max_by_key(|t| t.iter().filter(|r| r.len() > 2).count()).unwrap_or_default();
    if let Some(columns) = picked {
        return Ok(Read::Statements(vec![statement(&[], &widest, &columns)?]));
    }
    let width = widest.iter().map(Vec::len).max().unwrap_or(0);
    let mut full = widest.into_iter().filter(|r| r.len() == width);
    match full.next() {
        Some(columns) if width > 2 => Ok(Read::Unclear(Unclear { columns, sample: full.take(3).collect() })),
        _ => Err(Error::Invalid("file_unknown")),
    }
}

fn rows(text: &str, delimiter: u8) -> Vec<Vec<String>> {
    let mut reader = csv::ReaderBuilder::new().delimiter(delimiter).has_headers(false).flexible(true).from_reader(text.as_bytes());
    reader.records().filter_map(|r| r.ok()).map(|r| r.iter().map(|c| c.trim().to_owned()).collect()).collect()
}

fn statement(above: &[Vec<String>], rows: &[Vec<String>], columns: &Columns) -> Result<Statement> {
    let mut found = Statement { iban: above.iter().flatten().find_map(|c| iban(c)), ..Statement::default() };
    let mut balances = vec![];
    let mut currency = None;
    for row in rows {
        let cell = |i: Option<usize>| i.and_then(|i| row.get(i)).map(String::as_str).filter(|c| !c.is_empty());
        let pending = cell(columns.state).is_some_and(|s| ["vorgemerkt", "pending"].iter().any(|p| s.to_lowercase().contains(p)));
        let (Some(day), Some(amount)) = (cell(Some(columns.day)).and_then(day), cell(Some(columns.amount)).and_then(cents)) else { continue };
        if pending || amount == 0 {
            continue;
        }
        if let Some(this) = cell(columns.currency)
            && *currency.get_or_insert(this) != this
        {
            return Err(Error::Invalid("currency_mixed"));
        }
        let other = if amount < 0 { columns.paid_to } else { columns.paid_by };
        let name = cell(other).or(cell(columns.payee));
        let (payee, purpose) = named(name, cell(columns.purpose));
        found.entries.push(Entry { day, payee, purpose, iban: cell(columns.iban).and_then(iban), amount, nameless: name.is_none(), ..Entry::default() });
        balances.push(cell(columns.balance).and_then(cents));
        found.iban = found.iban.or_else(|| cell(columns.own_iban).and_then(iban));
    }
    let days = (found.entries.first(), found.entries.last());
    if let (Some(first), Some(last)) = days {
        let (newest, balance) = if first.day >= last.day { (first, balances.first()) } else { (last, balances.last()) };
        found.balance = balance.copied().flatten().map(|b| (newest.day, b)).or_else(|| balance_above(above));
    }
    Ok(found)
}

/// Some banks put everything into one text, as in
/// `Auftraggeber: Stadtwerke Buchungstext: Abschlag`.
fn named(payee: Option<&str>, purpose: Option<&str>) -> (String, String) {
    let purpose = purpose.unwrap_or_default();
    if let Some(payee) = payee {
        return (payee.to_owned(), purpose.to_owned());
    }
    let label = ["Auftraggeber:", "Empfänger:"].into_iter().find_map(|l| purpose.split_once(l));
    match label {
        Some((_, rest)) => {
            let (name, text) = rest.split_once("Buchungstext:").unwrap_or((rest, ""));
            (name.trim().to_owned(), text.trim().to_owned())
        }
        None => (purpose.to_owned(), String::new()),
    }
}

/// A line such as `Kontostand vom 22.12.2026:;1.245,87 €` above the table.
fn balance_above(above: &[Vec<String>]) -> Option<(jiff::civil::Date, i64)> {
    above.iter().find_map(|row| {
        let label = row.first()?.strip_prefix("Kontostand vom ")?;
        Some((day(label.trim_end_matches(':'))?, cents(row.get(1)?)?))
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn one(text: &str) -> Statement {
        match read(text, None).unwrap() {
            Read::Statements(mut list) => list.remove(0),
            Read::Unclear(_) => panic!("the columns were not recognised"),
        }
    }

    #[test]
    fn payer_and_recipient_in_columns_of_their_own() {
        let s = one("\"Girokonto\";\"DE02120300000000202051\"\n\"Kontostand vom 22.12.2026:\";\"1.245,87 €\"\n\"\"\n\
            \"Buchungsdatum\";\"Wertstellung\";\"Status\";\"Zahlungspflichtige*r\";\"Zahlungsempfänger*in\";\"Verwendungszweck\";\"Umsatztyp\";\"IBAN\";\"Betrag (€)\"\n\
            \"22.12.26\";\"\";\"Vorgemerkt\";\"ISSUER\";\"Markthalle Süd\";\"\";\"Ausgang\";\"\";\"-3\"\n\
            \"21.12.26\";\"21.12.26\";\"Gebucht\";\"ISSUER\";\"Markthalle Süd\";\"Einkauf\";\"Ausgang\";\"\";\"-38,66\"\n\
            \"30.11.26\";\"30.11.26\";\"Gebucht\";\"Muster GmbH\";\"Alex Beispiel\";\"Gehalt\";\"Eingang\";\"DE89370400440532013000\";\"2.940\"\n");
        assert_eq!(s.iban.as_deref(), Some("DE02120300000000202051"));
        assert_eq!(s.balance, Some((date(2026, 12, 22), 124587)));
        assert_eq!(s.entries.len(), 2, "what is only announced does not count yet");
        assert_eq!((s.entries[0].payee.as_str(), s.entries[0].amount), ("Markthalle Süd", -3866));
        assert_eq!((s.entries[1].payee.as_str(), s.entries[1].amount), ("Muster GmbH", 294000));
    }

    #[test]
    fn the_newest_balance_counts_whichever_way_the_file_is_sorted() {
        let head = "Buchung;Wertstellungsdatum;Auftraggeber/Empfänger;Buchungstext;Verwendungszweck;Saldo;Währung;Betrag;Währung\n";
        let old = "01.12.2026;01.12.2026;Hausverwaltung;Dauerauftrag;Miete;500,00;EUR;-890,00;EUR\n";
        let new = "05.12.2026;05.12.2026;Kino;Lastschrift;Karten;477,00;EUR;-23,00;EUR\n";
        for text in [format!("{head}{old}{new}"), format!("{head}{new}{old}")] {
            assert_eq!(one(&text).balance, Some((date(2026, 12, 5), 47700)));
        }
    }

    #[test]
    fn commas_between_quoted_cells() {
        let s = one(
            "\"Booking Date\",\"Value Date\",\"Partner Name\",\"Partner Iban\",Type,\"Payment Reference\",\"Amount (EUR)\"\n2026-12-04,2026-12-04,\"Kino, am Ring\",,Presentment,,-23.00\n",
        );
        assert_eq!((s.entries[0].payee.as_str(), s.entries[0].amount), ("Kino, am Ring", -2300));
    }

    #[test]
    fn a_name_inside_the_text() {
        let s = one(
            "\"Buchungstag\";\"Wertstellung (Valuta)\";\"Vorgang\";\"Buchungstext\";\"Umsatz in EUR\"\n\"23.11.2026\";\"23.11.2026\";\"Lastschrift\";\"Auftraggeber: Stadtwerke Buchungstext: Abschlag November\";\"-84,00\"\n",
        );
        assert_eq!((s.entries[0].payee.as_str(), s.entries[0].purpose.as_str()), ("Stadtwerke", "Abschlag November"));
    }

    #[test]
    fn a_table_without_a_header_asks_for_its_columns() {
        let text = "02.12.2026;Verkehrsbetriebe;02.12.2026;-58,00;EUR\n08.12.2026;Musik-Abo;08.12.2026;-10,99;EUR\n";
        assert!(matches!(read(text, None), Ok(Read::Unclear(u)) if u.columns.len() == 5 && u.sample.len() == 1));
        let Ok(Read::Statements(list)) = read(text, Some(Columns::parse("0,3,1,").unwrap())) else { panic!("not read") };
        assert_eq!(list[0].entries[1].payee, "Musik-Abo");
    }

    #[test]
    fn two_currencies_are_turned_down() {
        let text = "Datum;Name;Betrag;Währung\n01.12.2026;A;-1,00;EUR\n02.12.2026;B;-1,00;CHF\n";
        assert!(matches!(read(text, None), Err(Error::Invalid("currency_mixed"))));
    }
}

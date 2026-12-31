use serde::Serialize;

use super::dates::{Written, day_first};
use super::room::{Room, tables};
use super::{Read, cents, day, iban};
use crate::accounts;
use crate::error::{Error, Result};
use crate::intake::{Entry, Statement};
use crate::limits::cut;
use crate::payee::words;

const DAY: &[&str] = &["buchungstag", "buchungsdatum", "booking date", "belegdatum", "buchung", "datum", "transaction date", "posting date", "date", "day"];
const AMOUNT: &[&str] = &["betrag", "umsatz in", "umsatz", "amount", "value", "soll haben"];
/// Two columns some banks have for the amount.
const SPENT: &[&str] = &["soll", "debit", "money out"];
const GOT: &[&str] = &["haben", "credit", "money in"];
const PAYEE: &[&str] = &[
    "name zahlungsbeteiligter",
    "beguenstigter",
    "begünstigter",
    "auftraggeber",
    "empfänger",
    "empfaenger",
    "partner name",
    "payee",
    "merchant",
    "counterparty",
    "name",
];
const PAID_TO: &[&str] = &["zahlungsempfänger"];
const PAID_BY: &[&str] = &["zahlungspflichtige", "zahlungspflichtiger"];
/// One column that holds either the amount or an S or H beside it.
const SIDE: &[&str] = &["soll haben"];
const PURPOSE: &[&str] = &["verwendungszweck", "payment reference", "buchungstext", "beschreibung", "description", "reference", "text", "note"];
const OTHER_IBAN: &[&str] = &["iban zahlungsbeteiligter", "kontonummer iban", "partner iban", "iban"];
const OWN_IBAN: &[&str] = &["iban auftragskonto", "iban auftraggeberkonto", "iban kontoinhaber", "auftragskonto"];
const BALANCE: &[&str] = &["saldo", "balance"];
const STATE: &[&str] = &["status", "info"];
const CURRENCY: &[&str] = &["währung", "waehrung", "currency"];

/// A title becomes the name of an account.
const LONGEST_TITLE: usize = 200;

#[derive(Serialize)]
pub struct Unclear {
    columns: Vec<String>,
    sample: Vec<Vec<String>>,
}

#[derive(Default)]
pub struct Columns {
    day: Option<usize>,
    amount: Option<usize>,
    spent: Option<usize>,
    got: Option<usize>,
    side: Option<usize>,
    payee: Option<usize>,
    paid_to: Option<usize>,
    paid_by: Option<usize>,
    purpose: Option<usize>,
    iban: Option<usize>,
    own_iban: Option<usize>,
    balance: Option<usize>,
    state: Option<usize>,
    currency: Option<usize>,
    /// The currency in the name of the column with the amount.
    unit: Option<String>,
}

impl Columns {
    /// Day, amount, payee and purpose as the user picked them, as in `0,4,2,`.
    pub fn parse(text: &str) -> Result<Columns> {
        let mut picked = text.split(',').map(|n| n.parse().ok());
        let (day, amount) = (picked.next().flatten(), picked.next().flatten());
        if day.is_none() || amount.is_none() {
            return Err(Error::Invalid("columns_unknown"));
        }
        Ok(Columns { day, amount, payee: picked.next().flatten(), purpose: picked.next().flatten(), ..Columns::default() })
    }

    fn named(header: &[String]) -> Columns {
        let names: Vec<String> = header.iter().map(|h| words(h).join(" ")).collect();
        let is = |name: &str, wanted: &str| name.strip_prefix(wanted).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '));
        let find = |wanted: &[&str]| wanted.iter().find_map(|w| names.iter().position(|n| is(n, w)));
        let own_iban = find(OWN_IBAN);
        let amount = find(AMOUNT);
        let side = find(SIDE);
        Columns {
            day: find(DAY),
            amount,
            spent: find(SPENT).filter(|i| Some(*i) != side),
            got: find(GOT),
            side,
            payee: find(PAYEE),
            paid_to: find(PAID_TO),
            paid_by: find(PAID_BY),
            purpose: find(PURPOSE),
            iban: find(OTHER_IBAN).filter(|i| Some(*i) != own_iban),
            own_iban,
            balance: find(BALANCE),
            state: find(STATE),
            currency: find(CURRENCY),
            unit: amount.and_then(|i| currency(&header[i])),
        }
    }

    /// The columns of a line that names the needed ones and has no date of its
    /// own.
    fn of(header: &[String]) -> Option<Columns> {
        if header.iter().any(|c| written(c).is_some()) {
            return None;
        }
        Some(Columns::named(header)).filter(|c| c.day.is_some() && (c.amount.is_some() || c.spent.is_some()))
    }

    fn written(&self, row: &[String]) -> Option<Written> {
        written(row.get(self.day?)?)
    }

    /// What the user picked, with what else the header tells.
    fn completed(self, header: &[String]) -> Columns {
        let named = Columns::named(header);
        Columns {
            day: self.day,
            amount: self.amount.filter(|_| self.amount != named.spent && self.amount != named.got),
            payee: self.payee,
            paid_to: None,
            paid_by: None,
            purpose: self.purpose,
            unit: self.amount.and_then(|i| currency(header.get(i)?)),
            ..named
        }
    }
}

pub fn read(text: &str, picked: Option<Columns>, room: &mut Room) -> Result<Read> {
    let tables = tables(text)?;
    let mut list = vec![];
    let mut skipped = 0;
    if picked.is_none() {
        for rows in &tables {
            let mut heads = rows.iter().enumerate().filter_map(|(i, r)| Some((i, Columns::of(r)?))).peekable();
            if heads.peek().is_none() {
                continue;
            }
            let mut done = 0;
            while let Some((head, columns)) = heads.next() {
                let end = heads.peek().map_or(rows.len(), |next| next.0);
                skipped += table(&rows[done..head], &rows[head + 1..end], &columns, room, &mut list)?;
                // What stands behind the last booking is about the next table.
                let last = rows[head + 1..end].iter().rposition(|r| columns.written(r).is_some());
                done = head + 1 + last.map_or(0, |i| i + 1);
            }
            return Ok(Read::Statements { list, skipped });
        }
    }
    let widest = tables.into_iter().max_by_key(|t| t.iter().filter(|r| r.len() > 2).count()).unwrap_or_default();
    let width = widest.iter().map(Vec::len).max().unwrap_or(0);
    let Some(head) = widest.iter().position(|r| r.len() == width).filter(|_| width > 2) else { return Err(Error::Invalid("file_unknown")) };
    if let Some(columns) = picked {
        skipped = table(&widest[..head], &widest[head..], &columns.completed(&widest[head]), room, &mut list)?;
        return Ok(Read::Statements { list, skipped });
    }
    let mut full = widest.into_iter().filter(|r| r.len() == width);
    Ok(Read::Unclear(Unclear { columns: full.next().unwrap_or_default(), sample: full.take(3).collect() }))
}

/// Reads the lines under one header, which may belong to several accounts.
/// Returns how many of them were no use.
fn table(above: &[Vec<String>], rows: &[Vec<String>], columns: &Columns, room: &mut Room, list: &mut Vec<Statement>) -> Result<usize> {
    let number = above.iter().flatten().find_map(|c| iban(c));
    let title = above.iter().rev().find_map(|r| r.first()?.strip_prefix("Umsätze "));
    let days: Vec<Option<Written>> = rows.iter().map(|r| columns.written(r)).collect();
    let possible = |w: &Written| w.day(true).or(w.day(false)).is_some();
    let day_first = day_first(&days.iter().flatten().copied().filter(possible).collect::<Vec<_>>()).unwrap_or(true);
    let mut found: Vec<(Statement, Vec<Option<i64>>)> = vec![];
    let mut skipped = 0;
    for (row, written) in rows.iter().zip(days) {
        let cell = |i: Option<usize>| i.and_then(|i| row.get(i)).map(String::as_str).filter(|c| !c.is_empty());
        if cell(columns.state).is_some_and(|s| ["vorgemerkt", "pending"].iter().any(|p| s.to_lowercase().contains(p))) {
            continue;
        }
        let (day, amount) = (written.and_then(|w| w.day(day_first)), amount(cell, columns));
        let (Some(day), Some(amount)) = (day, amount) else {
            let unread = |i| cell(i).is_some_and(|c| c.contains(|c: char| c.is_ascii_digit()));
            skipped += usize::from(day.is_some() && unread(columns.amount) || amount.is_some() && unread(columns.day));
            continue;
        };
        if amount == 0 {
            continue;
        }
        let own = cell(columns.own_iban);
        let number = own.and_then(iban).or_else(|| number.clone());
        let title = own.filter(|_| number.is_none()).or(title).map(|t| cut(t, LONGEST_TITLE));
        let at = found.iter().position(|(s, _)| s.iban == number && s.title.as_deref() == title).unwrap_or(found.len());
        if at == accounts::TOO_MANY {
            return Err(Error::Invalid("accounts_too_many"));
        }
        if at == found.len() {
            found.push((Statement { iban: number, title: title.map(str::to_owned), ..Statement::default() }, vec![]));
        }
        let (statement, balances) = &mut found[at];
        let unit = cell(columns.currency).and_then(currency).or_else(|| cell(columns.amount).and_then(currency)).or_else(|| columns.unit.clone());
        if let Some(unit) = unit
            && *statement.currency.get_or_insert_with(|| unit.clone()) != unit
        {
            return Err(Error::Invalid("currency_mixed"));
        }
        let other = if amount < 0 { columns.paid_to } else { columns.paid_by };
        let name = cell(other).or(cell(columns.payee));
        let (payee, purpose, inside) = named(name, cell(columns.purpose));
        let nameless = name.is_none() && cell(columns.purpose).unwrap_or_default() == payee;
        let iban = cell(columns.iban).and_then(iban).or(inside);
        let entry = Entry { day, payee, purpose, iban, amount, nameless, ..Entry::default() };
        room.entry(&entry)?;
        statement.entries.push(entry);
        balances.push(cell(columns.balance).and_then(cents));
    }
    let alone = found.len() == 1;
    for (mut statement, balances) in found {
        statement.balance = closing(&statement.entries, &balances).or_else(|| balance_above(above).filter(|_| alone));
        list.push(statement);
    }
    Ok(skipped)
}

fn written(cell: &str) -> Option<Written> {
    Written::read(cell.split([' ', 'T']).next()?)
}

fn amount<'a>(cell: impl Fn(Option<usize>) -> Option<&'a str>, columns: &Columns) -> Option<i64> {
    // The user may have picked a column with dates.
    let dated = |c: &&str| written(c).and_then(|w| w.day(true)).is_some();
    let one = |i| cell(i).filter(|c| !dated(c)).and_then(cents);
    let out = cell(columns.side) == Some("S");
    one(columns.amount).map(|a| if out { -a.abs() } else { a }).or_else(|| match (one(columns.spent), one(columns.got)) {
        (None, None) => None,
        (spent, got) => Some(got.unwrap_or(0).abs() - spent.unwrap_or(0).abs()),
    })
}

/// The three letters at the end of `EUR`, `Umsatz in EUR` or `12,00 EUR`.
fn currency(text: &str) -> Option<String> {
    if text.contains('€') {
        return Some("EUR".into());
    }
    let last = text.split(|c: char| !c.is_alphabetic()).rfind(|w| !w.is_empty())?;
    (last.len() == 3 && last.bytes().all(|b| b.is_ascii_uppercase())).then(|| last.to_owned())
}

/// The balance in the line that came last.
fn closing(entries: &[Entry], balances: &[Option<i64>]) -> Option<(jiff::civil::Date, i64)> {
    let (first, last) = (entries.first()?, entries.last()?);
    // On a single day only the balances tell in which order the lines stand.
    let grows = || (1..entries.len()).all(|i| balances[i] == balances[i - 1].map(|b| b + entries[i].amount));
    let last_is_newest = first.day < last.day || first.day == last.day && grows();
    let (newest, balance) = if last_is_newest { (last, balances.last()) } else { (first, balances.first()) };
    Some((newest.day, (*balance?)?))
}

/// Some banks put everything into one text, as in
/// `Empfänger: Hausverwaltung Kto/IBAN: DE89... BLZ/BIC: COBADEFFXXX Buchungstext: Miete`.
fn named(payee: Option<&str>, purpose: Option<&str>) -> (String, String, Option<String>) {
    let purpose = purpose.unwrap_or_default();
    if let Some(payee) = payee {
        return (payee.to_owned(), purpose.to_owned(), None);
    }
    let label = ["Auftraggeber:", "Empfänger:"].into_iter().find_map(|l| purpose.split_once(l));
    match label {
        Some((_, rest)) => {
            let (name, text) = rest.split_once("Buchungstext:").unwrap_or((rest, ""));
            let (name, number) = name.split_once("Kto/IBAN:").unwrap_or((name, ""));
            (name.trim().to_owned(), text.trim().to_owned(), number.split("BLZ/BIC:").next().and_then(iban))
        }
        None => (purpose.to_owned(), String::new(), None),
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

    fn read(text: &str, picked: Option<Columns>) -> Result<Read> {
        super::read(text, picked, &mut Room::default())
    }

    fn one(text: &str) -> Statement {
        match read(text, None).unwrap() {
            Read::Statements { mut list, .. } => list.remove(0),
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
    fn the_last_balance_of_a_single_day_counts_whichever_way_the_file_is_sorted() {
        let head = "Datum;Name;Betrag;Saldo\n";
        let (old, new) = ("22.12.2026;Kiosk;-10,00;990,00\n", "22.12.2026;Kino;-20,00;970,00\n");
        for text in [format!("{head}{old}{new}"), format!("{head}{new}{old}")] {
            assert_eq!(one(&text).balance, Some((date(2026, 12, 22), 97000)));
        }
    }

    #[test]
    fn the_whole_file_settles_whether_the_month_comes_first() {
        let days = |dates: [&str; 2]| {
            one(&format!("Date,Description,Amount\n{},Shop,-1.00\n{},Shop,-2.00\n", dates[0], dates[1])).entries.iter().map(|e| e.day).collect::<Vec<_>>()
        };
        assert_eq!(days(["12/03/2026", "12/14/2026"]), [date(2026, 12, 3), date(2026, 12, 14)]);
        assert_eq!(days(["03/12/2026", "14/12/2026"]), [date(2026, 12, 3), date(2026, 12, 14)]);
        assert_eq!(days(["03-12-2026", "14-12-2026"]), [date(2026, 12, 3), date(2026, 12, 14)]);
    }

    #[test]
    fn only_debit_and_credit() {
        let s = one("Date,Description,Debit,Credit\n2026-12-01,Rent,890.00,\n2026-12-02,Salary,,2100.00\n");
        assert_eq!((s.entries[0].amount, s.entries[1].amount), (-89000, 210000));
        let Ok(Read::Statements { list, .. }) =
            read("When,What,Debit,Credit\n2026-12-01,Rent,890.00,\n2026-12-02,Salary,,2100.00\n", Some(Columns::parse("0,2,1,").unwrap()))
        else {
            panic!("not read")
        };
        assert_eq!((list[0].entries[0].amount, list[0].entries[1].amount), (-89000, 210000));
    }

    #[test]
    fn one_impossible_day_does_not_unsettle_the_others() {
        let s = one("Date,Description,Amount\n12/03/2026,Shop,-1.00\n12/14/2026,Shop,-2.00\n02/30/2026,Shop,-3.00\n");
        assert_eq!(s.entries.iter().map(|e| e.day).collect::<Vec<_>>(), [date(2026, 12, 3), date(2026, 12, 14)]);
    }

    #[test]
    fn debit_and_credit_in_one_column() {
        let amounts = |text| one(text).entries.iter().map(|e| e.amount).collect::<Vec<_>>();
        assert_eq!(amounts("Buchungstag;Soll/Haben;Vwz.0\n01.12.2026;2.940,00;Gehalt\n02.12.2026;-84,00;Strom\n"), [294000, -8400]);
        assert_eq!(amounts("Buchungstag;Vorgang;Umsatz;Soll/Haben\n01.12.2026;Gehalt;2.940,00;H\n02.12.2026;Strom;84,00;S\n"), [294000, -8400]);
    }

    #[test]
    fn accounts_without_an_iban_go_by_their_number() {
        let text = "Auftragskonto;Buchungstag;Verwendungszweck;Betrag\n1234567;01.12.2026;Miete;-890,00\n7654321;02.12.2026;Zinsen;5,00\n1234567;03.12.2026;Strom;-84,00\n";
        let Ok(Read::Statements { list, .. }) = read(text, None) else { panic!("not read") };
        let seen: Vec<_> = list.iter().map(|s| (s.iban.as_deref(), s.title.as_deref(), s.entries.len())).collect();
        assert_eq!(seen, [(None, Some("1234567"), 2), (None, Some("7654321"), 1)]);
    }

    #[test]
    fn a_second_table_has_an_iban_and_a_balance_of_its_own() {
        let part = |iban, balance, rows| format!("Konto;{iban}\nKontostand vom 22.12.2026:;{balance}\nArt;Datum;Name;Betrag\n{rows}");
        let first = |rows| part("DE02120300000000202051", "100,00", rows) + &part("DE75512108001245126199", "200,00", "Karte;02.12.2026;Kino;-5,00\n");
        for (rows, count) in [("Karte;01.12.2026;Kiosk;-4,00\n", 2), ("", 1)] {
            let Ok(Read::Statements { list, .. }) = read(&first(rows), None) else { panic!("not read") };
            let second = &list[count - 1];
            assert_eq!(list.len(), count);
            assert_eq!((second.iban.as_deref(), second.balance), (Some("DE75512108001245126199"), Some((date(2026, 12, 22), 20000))));
        }
    }

    #[test]
    fn an_exported_table_is_read_in_english() {
        let s = one("Date,Name,Amount,Category,Subcategory,Account,Note\n2026-12-03,Dach,-1234.50,Housing,Rent,Giro,\"Flur, oben\"\n");
        assert_eq!((s.entries[0].payee.as_str(), s.entries[0].purpose.as_str(), s.entries[0].amount), ("Dach", "Flur, oben", -123_450));
        let s = one("No.,Date,Name,Amount,Full amount,Category,Subcategory,Account,Note,Receipt\n001,2026-12-03,Dach,-30.00,-100.00,Housing,,Giro,,\n");
        assert_eq!((s.entries[0].payee.as_str(), s.entries[0].amount), ("Dach", -3000));
    }

    #[test]
    fn a_table_of_an_english_bank_names_its_columns_in_its_own_way() {
        for head in ["Transaction Date,Merchant,Amount", "Posting Date,Counterparty,Value", "Day,Name,Amount"] {
            let s = one(&format!("{head}\n2026-12-03,Shop,-1.00\n"));
            assert_eq!((s.entries[0].payee.as_str(), s.entries[0].amount), ("Shop", -100), "{head}");
        }
        let s = one("Date,Description,Money Out,Money In\n2026-12-01,Rent,890.00,\n2026-12-02,Salary,,2100.00\n");
        assert_eq!((s.entries[0].amount, s.entries[1].amount), (-89_000, 210_000));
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
        let Ok(Read::Statements { list, .. }) = read(text, Some(Columns::parse("0,3,1,").unwrap())) else { panic!("not read") };
        assert_eq!(list[0].entries[1].payee, "Musik-Abo");
        assert!(matches!(read(text, Some(Columns::parse("0,2,1,").unwrap())), Ok(Read::Statements { list, skipped: 2 }) if list.is_empty()));
    }

    #[test]
    fn two_currencies_are_turned_down() {
        let text = "Datum;Name;Betrag;Währung\n01.12.2026;A;-1,00;EUR\n02.12.2026;B;-1,00;CHF\n";
        assert!(matches!(read(text, None), Err(Error::Invalid("currency_mixed"))));
    }

    #[test]
    fn a_long_title_above_many_accounts_is_cut() {
        let numbers = ["DE02120300000000202051", "DE89370400440532013000"];
        let rows = numbers.map(|n| format!("{n};01.12.2026;Miete;-890,00\n")).concat();
        let text = format!("Umsätze {}\nAuftragskonto;Buchungstag;Verwendungszweck;Betrag\n{rows}", "G".repeat(1000));
        let Ok(Read::Statements { list, .. }) = read(&text, None) else { panic!("not read") };
        assert_eq!(list.iter().map(|s| s.title.as_ref().unwrap().len()).collect::<Vec<_>>(), [200, 200]);
    }

    #[test]
    fn a_table_with_an_account_in_every_line_is_turned_down() {
        let rows: String = (0..=accounts::TOO_MANY).map(|n| format!("{n};01.12.2026;Miete;-890,00\n")).collect();
        let text = format!("Auftragskonto;Buchungstag;Verwendungszweck;Betrag\n{rows}");
        assert!(matches!(read(&text, None), Err(Error::Invalid("accounts_too_many"))));
    }
}

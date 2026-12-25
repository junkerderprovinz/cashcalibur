//! QIF, lines that begin with a letter for what they hold. The format has no
//! account numbers and does not say whether the day or the month comes first.

use jiff::civil::Date;

use super::cents;
use crate::calendar::{days_between, days_later};
use crate::error::{Error, Result};
use crate::intake::{Entry, Statement};

/// Lists of something else than bookings of money.
const OTHER: [&str; 9] = ["invst", "cat", "class", "memorized", "security", "prices", "tag", "budget", "template"];

pub fn begins(text: &str) -> bool {
    let first = text.trim_start().to_lowercase();
    ["!type:", "!account", "!option:", "!clear:"].iter().any(|start| first.starts_with(start))
}

#[derive(Default)]
struct Record {
    day: Option<Written>,
    amount: Option<i64>,
    payee: String,
    memo: String,
    /// A category, or an account in brackets.
    category: String,
}

#[derive(Default)]
struct Section {
    account: String,
    records: Vec<Record>,
}

#[derive(PartialEq)]
enum Part {
    Bookings,
    Account,
    Other,
}

pub fn read(text: &str) -> Result<Vec<Statement>> {
    let mut sections = sections(text).into_iter();
    let mut all = sections.next().ok_or(Error::Invalid("file_empty"))?;
    for section in sections {
        if section.account != all.account {
            // There is nothing in the file to find the accounts by.
            return Err(Error::Invalid("file_mixed"));
        }
        all.records.extend(section.records);
    }
    statement(all).map(|s| vec![s])
}

fn sections(text: &str) -> Vec<Section> {
    let (mut part, mut account) = (Part::Other, String::new());
    let mut list: Vec<Section> = vec![];
    let mut record = Record::default();
    for line in text.lines() {
        let Some(field) = line.chars().next() else { continue };
        let value = line[field.len_utf8()..].trim();
        if field == '!' {
            let head = value.to_lowercase();
            if head.starts_with("account") {
                part = Part::Account;
            } else if let Some(kind) = head.strip_prefix("type:") {
                part = if OTHER.iter().any(|o| kind.starts_with(o)) { Part::Other } else { Part::Bookings };
                list.push(Section { account: account.clone(), records: vec![] });
            }
        } else if part == Part::Account && field == 'N' {
            account = value.to_owned();
        } else if part == Part::Bookings {
            match field {
                'D' => record.day = Written::read(value),
                'T' | 'U' => record.amount = cents(value),
                'P' => record.payee = value.to_owned(),
                'M' => record.memo = value.to_owned(),
                'L' => record.category = value.to_owned(),
                '^' => {
                    if let Some(section) = list.last_mut() {
                        section.records.push(std::mem::take(&mut record));
                    }
                }
                _ => {}
            }
        }
    }
    list.retain(|s| !s.records.is_empty());
    list
}

fn statement(section: Section) -> Result<Statement> {
    let day_first = day_first(&section.records).ok_or(Error::Invalid("file_unknown"))?;
    let own = format!("[{}]", section.account);
    let mut read = Statement::default();
    for r in section.records {
        let (Some(day), Some(amount)) = (r.day.and_then(|d| d.day(day_first)), r.amount) else { continue };
        if r.payee.eq_ignore_ascii_case("opening balance") || r.category == own {
            read.balance = Some((days_later(day, -1), amount));
            continue;
        }
        let nameless = r.payee.is_empty();
        let (payee, purpose) = if nameless { (r.memo, String::new()) } else { (r.payee, r.memo) };
        read.entries.push(Entry { day, payee, purpose, amount, nameless, ..Entry::default() });
    }
    if read.entries.is_empty() { Err(Error::Invalid("file_empty")) } else { Ok(read) }
}

/// A date of which the order is not known yet.
#[derive(Clone, Copy)]
struct Written {
    first: i8,
    second: i8,
    year: i16,
    /// Written in a way that only exists with the day first.
    certain: bool,
}

impl Written {
    fn read(text: &str) -> Option<Written> {
        if text.len() == 8 && text.bytes().all(|b| b.is_ascii_digit()) {
            return Some(Written { first: text[6..].parse().ok()?, second: text[4..6].parse().ok()?, year: text[..4].parse().ok()?, certain: true });
        }
        let parts: Vec<&str> = text.split(['/', '-', '.', '\'', ' ']).filter(|p| !p.is_empty()).collect();
        let [a, b, c] = parts[..] else { return None };
        if a.len() == 4 {
            return Some(Written { first: c.parse().ok()?, second: b.parse().ok()?, year: a.parse().ok()?, certain: true });
        }
        let year = match c.parse().ok()? {
            year @ 0..70 => 2000 + year,
            year @ 70..100 => 1900 + year,
            year => year,
        };
        Some(Written { first: a.parse().ok()?, second: b.parse().ok()?, year, certain: text.contains('.') })
    }

    fn day(self, day_first: bool) -> Option<Date> {
        let (day, month) = if day_first || self.certain { (self.first, self.second) } else { (self.second, self.first) };
        Date::new(self.year, month, day).ok()
    }
}

/// A number above twelve settles the order. Without one it is the order in
/// which the bookings lie closer together.
fn day_first(records: &[Record]) -> Option<bool> {
    let span = |day_first| {
        let days = records.iter().filter_map(|r| r.day).map(|d| d.day(day_first)).collect::<Option<Vec<_>>>()?;
        Some(days_between(*days.iter().min()?, *days.iter().max()?))
    };
    [true, false].into_iter().filter_map(|order| Some((span(order)?, order))).min_by_key(|(span, _)| *span).map(|(_, order)| order)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn days(dates: &[&str]) -> Vec<Date> {
        let text = dates.iter().map(|d| format!("D{d}\nT-1.00\nPShop\n^\n")).collect::<String>();
        read(&format!("!Type:Bank\n{text}")).unwrap()[0].entries.iter().map(|e| e.day).collect()
    }

    #[test]
    fn bookings_with_splits_and_an_opening_balance() {
        let s = &read(
            "!Type:Bank\r\nD12/01/2026\r\nT1,000.00\r\nPOpening Balance\r\nL[Checking]\r\n^\r\nD12/14/2026\r\nU-1,234.56\r\nT-1,234.56\r\nPSupermarket\r\nMWeekly\r\nLFood\r\nSFood\r\n$-1,000.00\r\nSHome\r\n$-234.56\r\n^\r\n",
        )
        .unwrap()[0];
        assert_eq!(s.balance, Some((date(2026, 11, 30), 100000)));
        assert_eq!(s.entries.len(), 1);
        let e = &s.entries[0];
        assert_eq!((e.day, e.payee.as_str(), e.purpose.as_str(), e.amount), (date(2026, 12, 14), "Supermarket", "Weekly", -123456));
    }

    #[test]
    fn the_order_of_day_and_month_follows_from_the_whole_file() {
        assert_eq!(days(&["03/12/2026", "14/12/2026"]), [date(2026, 12, 3), date(2026, 12, 14)]);
        assert_eq!(days(&["12/03/26", "12/14/26"]), [date(2026, 12, 3), date(2026, 12, 14)]);
        assert_eq!(days(&["12/03/2026", "12/07/2026", "12/11/2026"]), [date(2026, 12, 3), date(2026, 12, 7), date(2026, 12, 11)]);
        assert_eq!(days(&["12/ 3'26", "12/14'26"]), [date(2026, 12, 3), date(2026, 12, 14)]);
        assert_eq!(days(&["03.12.2026", "03.11.2026"]), [date(2026, 12, 3), date(2026, 11, 3)]);
        assert_eq!(days(&["2026-12-03", "20261103"]), [date(2026, 12, 3), date(2026, 11, 3)]);
    }

    #[test]
    fn only_lists_of_money_are_read() {
        let file = "!Type:Cat\nNFood\nE\n^\n!Account\nNGiro\nTBank\n^\n!Type:Bank\nD03/12/2026\nT-5,50\nPKiosk\n^\n!Account\nNDepot\nTInvst\n^\n!Type:Invst\nD03/12/2026\nT-9\n^\n";
        let s = &read(file).unwrap()[0];
        assert_eq!((s.entries.len(), s.entries[0].amount), (1, -550));
    }

    #[test]
    fn several_accounts_in_one_file_are_turned_down() {
        let one = |name: &str| format!("!Account\nN{name}\nTBank\n^\n!Type:Bank\nD03/12/2026\nT-5\nPKiosk\n^\n");
        assert!(matches!(read(&(one("A") + &one("B"))), Err(Error::Invalid("file_mixed"))));
    }
}

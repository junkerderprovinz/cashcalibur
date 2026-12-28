//! QIF, lines that begin with a letter for what they hold. The format has no
//! account numbers and does not say whether the day or the month comes first.

use super::cents;
use super::dates::{Written, day_first};
use super::room::Room;
use crate::calendar::days_later;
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
struct Section<'a> {
    account: &'a str,
    records: Vec<Record>,
}

#[derive(PartialEq)]
enum Part {
    Bookings,
    Account,
    Other,
}

pub fn read(text: &str, room: &mut Room) -> Result<Vec<Statement>> {
    let mut sections = sections(text, room)?.into_iter();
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

fn sections<'a>(text: &'a str, room: &mut Room) -> Result<Vec<Section<'a>>> {
    let (mut part, mut account) = (Part::Other, "");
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
                list.pop_if(|last| last.records.is_empty());
                list.push(Section { account, records: vec![] });
            }
        } else if part == Part::Account && field == 'N' {
            account = value;
        } else if part == Part::Bookings {
            match field {
                'D' => record.day = Written::read(value),
                'T' | 'U' => record.amount = cents(value),
                'P' => record.payee = value.to_owned(),
                'M' => record.memo = value.to_owned(),
                'L' => record.category = value.to_owned(),
                '^' => {
                    room.take(1, 0)?;
                    if let Some(section) = list.last_mut() {
                        section.records.push(std::mem::take(&mut record));
                    }
                }
                _ => {}
            }
        }
    }
    list.retain(|s| !s.records.is_empty());
    Ok(list)
}

fn statement(section: Section) -> Result<Statement> {
    let days: Vec<Written> = section.records.iter().filter_map(|r| r.day).collect();
    let day_first = day_first(&days).ok_or(Error::Invalid("file_unknown"))?;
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

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, date};

    use super::*;

    fn read(text: &str) -> Result<Vec<Statement>> {
        super::read(text, &mut Room::default())
    }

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
    fn a_booking_every_month_stays_on_its_day() {
        let months = [2, 3, 4, 5, 12];
        let first = months.map(|m| format!("01/{m:02}/2026"));
        assert_eq!(days(&first.each_ref().map(String::as_str)), months.map(|m| date(2026, m, 1)));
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

    #[test]
    fn only_as_many_records_as_there_is_room_for_are_read() {
        let file = format!("!Account\nNGiro\n^\n{}D03/12/2026\nT-5\nPKiosk\n^\n^\n", "!Type:Bank\n".repeat(3));
        assert_eq!(super::read(&file, &mut Room::of(2, 0)).unwrap()[0].entries.len(), 1);
        assert!(matches!(super::read(&file, &mut Room::of(1, 0)), Err(Error::Invalid("file_too_large"))));
    }
}

//! QIF as a whole move, with all accounts, their categories and the parts of
//! divided bookings.

use std::cmp::Ordering;
use std::collections::HashSet;

use super::apps::{Found, Row, first_named, label, payable};
use crate::error::{Error, Result};
use crate::import::dates::{self, Written};
use crate::import::room::{MOST_DECODED, MOST_ROWS, too_large};
use crate::import::{cents, decode, qif};
use crate::intake::Entry;
use crate::limits::cut;

/// Lists that hold no bookings.
const LISTS: [&str; 6] = ["memorized", "security", "prices", "tag", "budget", "template"];

/// Long enough for a path of categories. Each slash in one is looked at.
const LONGEST_CATEGORY: usize = 500;

const OPENINGS: [&str; 3] = ["opening balance", "eröffnungssaldo", "anfangssaldo"];

pub fn read(bytes: &[u8]) -> Result<Found> {
    let text = decode(bytes, MOST_DECODED)?;
    let text = text.trim_start_matches('\u{feff}');
    if qif::begins(text) { File::of(text)?.found() } else { Err(Error::Invalid("file_unknown")) }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Bookings,
    Trades,
    Accounts,
    Categories,
    Classes,
    Other,
}

#[derive(Default)]
struct Record<'a> {
    day: &'a str,
    amount: i64,
    payee: &'a str,
    memo: &'a str,
    /// A category, or an account in brackets.
    category: &'a str,
    parts: Vec<Split<'a>>,
}

#[derive(Default)]
struct Split<'a> {
    category: &'a str,
    memo: &'a str,
    amount: i64,
}

#[derive(Default)]
struct Section<'a> {
    account: &'a str,
    records: Vec<Record<'a>>,
}

#[derive(Default)]
struct File<'a> {
    sections: Vec<Section<'a>>,
    categories: HashSet<&'a str>,
    classes: HashSet<&'a str>,
    trades: usize,
    /// What the file says itself about the order of day and month.
    day_first: Option<bool>,
}

impl<'a> File<'a> {
    fn of(text: &'a str) -> Result<File<'a>> {
        let (mut part, mut account) = (Part::Other, "");
        let mut left = MOST_ROWS;
        let mut file = File::default();
        let mut record = Record::default();
        for line in text.lines() {
            let Some(field) = line.chars().next() else { continue };
            let value = line[field.len_utf8()..].trim();
            match (part, field) {
                (_, '!') => {
                    let head = value.to_lowercase();
                    match head.as_str() {
                        "option:mdy" => file.day_first = Some(false),
                        "option:dmy" => file.day_first = Some(true),
                        "account" => part = Part::Accounts,
                        _ => {}
                    }
                    if let Some(kind) = head.strip_prefix("type:") {
                        part = kind_of(kind);
                        if part == Part::Bookings {
                            file.sections.push(Section { account, records: vec![] });
                        }
                    }
                }
                (Part::Accounts, 'N') => account = value,
                (Part::Categories, 'N') => drop(file.categories.insert(value)),
                (Part::Classes, 'N') => drop(file.classes.insert(value)),
                (Part::Trades, '^') => file.trades += 1,
                (Part::Bookings, 'D') => record.day = value,
                (Part::Bookings, 'T' | 'U') => record.amount = payable(cents(value).unwrap_or(0))?,
                (Part::Bookings, 'P') => record.payee = value,
                (Part::Bookings, 'M') => record.memo = value,
                (Part::Bookings, 'L') => record.category = cut(value, LONGEST_CATEGORY),
                (Part::Bookings, 'S') => {
                    left = left.checked_sub(1).ok_or_else(too_large)?;
                    record.parts.push(Split { category: cut(value, LONGEST_CATEGORY), ..Split::default() });
                }
                (Part::Bookings, 'E' | '$') => {
                    if let Some(split) = record.parts.last_mut() {
                        match field {
                            'E' => split.memo = value,
                            _ => split.amount = payable(cents(value).unwrap_or(0))?,
                        }
                    }
                }
                (Part::Bookings, '^') => {
                    left = left.checked_sub(1).ok_or_else(too_large)?;
                    if let Some(section) = file.sections.last_mut() {
                        section.records.push(std::mem::take(&mut record));
                    }
                }
                _ => {}
            }
        }
        Ok(file)
    }

    /// Lexware writes the month first even with dots, so what fits most days
    /// comes before what the file says and how it is written.
    fn day_first(&self) -> bool {
        let texts = || self.sections.iter().flat_map(|s| &s.records).map(|r| r.day);
        let days: Vec<Written> = texts().filter_map(written).collect();
        let fitting = |day_first| days.iter().filter(|d| d.day(day_first).is_some()).count();
        match fitting(true).cmp(&fitting(false)) {
            Ordering::Equal => self.day_first.unwrap_or_else(|| texts().any(|t| t.contains('.')) || dates::day_first(&days).unwrap_or(true)),
            more => more.is_gt(),
        }
    }

    fn found(self) -> Result<Found> {
        let day_first = self.day_first();
        let mut found = Found { trades: self.trades, ..Found::default() };
        for section in &self.sections {
            let is_opening = |r: &Record| OPENINGS.contains(&r.payee.to_lowercase().as_str());
            let account = match section.account {
                "" => section.records.iter().find(|r| is_opening(r)).and_then(|r| in_brackets(r.category)).unwrap_or_default(),
                named => named,
            };
            for record in &section.records {
                if is_opening(record) || !account.is_empty() && in_brackets(record.category) == Some(account) {
                    found.openings.entry(account.to_owned()).or_default().amount += record.amount;
                    continue;
                }
                let Some(day) = written(record.day).and_then(|d| d.day(day_first)) else {
                    found.undated += usize::from(record.amount != 0);
                    continue;
                };
                for Split { category, memo, amount } in record.divided() {
                    let other = in_brackets(category);
                    let category = self.without_class(category);
                    let (group, name) = category.rsplit_once(':').unwrap_or(("", category));
                    let nameless = record.payee.is_empty();
                    let payee = first_named([record.payee, other.unwrap_or_default(), record.memo]);
                    found.add(Row {
                        account: account.to_owned(),
                        entry: Entry {
                            day,
                            payee: payee.to_owned(),
                            purpose: if payee == record.memo { "" } else { record.memo }.to_owned(),
                            amount,
                            nameless,
                            ..Entry::default()
                        },
                        label: label(group, name),
                        note: Some(memo).filter(|m| !m.is_empty()).map(str::to_owned),
                        moved: other.is_some(),
                        other: other.map(str::to_owned),
                        ..Row::default()
                    })?;
                }
            }
        }
        Ok(found)
    }

    /// A class follows its category behind a slash, which may also be part of
    /// the category's own name.
    fn without_class(&self, category: &'a str) -> &'a str {
        if self.categories.contains(category) {
            return category;
        }
        let class = |(at, _): &(usize, &str)| self.classes.contains(&category[at + 1..]) || self.categories.contains(&category[..*at]);
        category.match_indices('/').find(class).map_or(category, |(at, _)| &category[..at])
    }
}

impl<'a> Record<'a> {
    /// The parts, or the whole as its only one. What they leave open is one
    /// more part, unless it is only the cents lost by rounding.
    fn divided(&self) -> Vec<Split<'a>> {
        if self.parts.is_empty() {
            return vec![Split { category: self.category, memo: "", amount: self.amount }];
        }
        let mut parts: Vec<Split> = self.parts.iter().map(|p| Split { ..*p }).collect();
        let left = self.amount - parts.iter().map(|p| p.amount).sum::<i64>();
        match parts.last_mut() {
            Some(last) if left.unsigned_abs() <= self.parts.len() as u64 => last.amount += left,
            _ => parts.push(Split { amount: left, ..Split::default() }),
        }
        parts
    }
}

fn kind_of(kind: &str) -> Part {
    let is = |names: &[&str]| names.iter().any(|n| kind.starts_with(n));
    if is(&["invst", "port"]) {
        Part::Trades
    } else if is(&["cat"]) {
        Part::Categories
    } else if is(&["class"]) {
        Part::Classes
    } else if is(&LISTS) {
        Part::Other
    } else {
        Part::Bookings
    }
}

/// With slashes, as dots would settle that the day comes first.
fn written(day: &str) -> Option<Written> {
    Written::read(&day.replace('.', "/"))
}

/// The account of a move, behind which a class may follow.
fn in_brackets(category: &str) -> Option<&str> {
    Some(category.strip_prefix('[')?.split_once(']')?.0)
}

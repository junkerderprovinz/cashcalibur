//! Days in files that do not say whether the day or the month comes first.

use jiff::civil::Date;

use crate::calendar::{days_between, months_later};

/// A date of which the order is not known yet.
#[derive(Clone, Copy)]
pub struct Written {
    first: i8,
    second: i8,
    year: i16,
    /// Written in a way that only exists with the day first.
    pub certain: bool,
}

impl Written {
    pub fn read(text: &str) -> Option<Written> {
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

    pub fn day(self, day_first: bool) -> Option<Date> {
        let (day, month) = if day_first || self.certain { (self.first, self.second) } else { (self.second, self.first) };
        Date::new(self.year, month, day).ok()
    }
}

/// A number above twelve settles the order. Without one it is the order that
/// makes a standing order out of the bookings, or else the one in which they
/// lie closer together.
pub fn day_first(all: &[Written]) -> Option<bool> {
    let rank = |day_first| {
        let mut days = all.iter().map(|d| d.day(day_first)).collect::<Option<Vec<_>>>()?;
        days.sort_unstable();
        days.dedup();
        Some((!monthly(&days), days_between(*days.first()?, *days.last()?)))
    };
    [true, false].into_iter().filter_map(|order| Some((rank(order)?, order))).min_by_key(|(rank, _)| *rank).map(|(_, order)| order)
}

/// Whether sorted days are the same one of different months, most of them a
/// month apart.
fn monthly(days: &[Date]) -> bool {
    let next = days.windows(2).filter(|w| months_later(w[0], 1) == w[1]).count();
    days.len() > 2 && days.windows(2).all(|w| w[0].day() == w[1].day()) && next * 2 >= days.len()
}

//! Until when a contract can be cancelled. The client works it out in the same
//! way, and both are tested with the cases in `notice-cases.json`.

use jiff::civil::Date;

use crate::calendar::{days_later, months_later, moved};

const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/// The last day of the minimum term. A year from the 15th of March ends on the
/// 14th.
pub fn term_end(start: Option<Date>, months: Option<i32>) -> Option<Date> {
    let (start, end) = (start?, months_later(start?, months?));
    Some(if end.day() < start.day() { end } else { days_later(end, -1) })
}

/// The last day to cancel a contract to the end of its minimum term, or None
/// if its notice does not say how long before that has to be.
pub fn term_deadline(notice: &str, end: Date) -> Option<Date> {
    let open = notice.contains("Monatsende") || notice.to_lowercase().contains("jederzeit");
    (open || yearly(notice, end.year()).is_some()).then(|| ahead(notice, end))
}

/// The last day to cancel a contract at the end of its minimum term `term`, or
/// afterwards if it ends once a year. The client writes a notice as in
/// `3 Monate zum Jahresende` or `6 Wochen zum 15. März`.
pub fn deadline(notice: &str, term: Option<Date>, today: Date) -> Option<Date> {
    if let Some(by) = term.and_then(|end| term_deadline(notice, end)).filter(|by| *by >= today) {
        return Some(by);
    }
    let end = yearly(notice, today.year())?;
    [end, months_later(end, 12), months_later(end, 24)].into_iter().map(|end| ahead(notice, end)).find(|by| *by >= today)
}

fn yearly(notice: &str, year: i16) -> Option<Date> {
    if notice.contains("Jahresende") {
        return Date::new(year, 12, 31).ok();
    }
    let words = words(notice);
    let at = words.windows(3).find(|w| w[0].eq_ignore_ascii_case("zum") && MONTHS.contains(&w[2]))?;
    let month = MONTHS.iter().position(|m| *m == at[2])? as i8 + 1;
    Date::new(year, month, 1).ok()?.with().day(at[1].trim_end_matches('.').parse().ok()?).build().ok()
}

fn ahead(notice: &str, end: Date) -> Date {
    let words = words(notice);
    let units = [("Tag", "d"), ("Woche", "w"), ("Monat", "m")];
    let period = words.windows(2).find_map(|w| units.iter().find(|(word, _)| w[1].starts_with(word)).map(|(_, unit)| format!("{}{unit}", w[0])));
    let period = period.unwrap_or_default();
    let day = moved(end, &period, -1).unwrap_or(end);
    if period.ends_with('m') && end == end.last_of_month() { day.last_of_month() } else { day }
}

fn words(notice: &str) -> Vec<&str> {
    notice.split([' ', ',']).collect()
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Case {
        case: String,
        today: Date,
        notice: String,
        start: Option<Date>,
        term: Option<i32>,
        by: Option<Date>,
    }

    #[test]
    fn a_notice_and_a_term_lead_to_the_last_day_to_cancel() {
        let cases: Vec<Case> = serde_json::from_str(include_str!("notice-cases.json")).unwrap();
        for c in cases {
            assert_eq!(deadline(&c.notice, term_end(c.start, c.term), c.today), c.by, "{}", c.case);
        }
    }
}

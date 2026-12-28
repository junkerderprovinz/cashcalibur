use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, ToSpan};

/// Months that reach either end of the calendar from today and still fit into a
/// span.
const FAR: i32 = 200_000;

/// The same day some months later, or the last day of a month that is shorter.
pub fn months_later(day: Date, months: i32) -> Date {
    day.saturating_add(Span::new().months(months.clamp(-FAR, FAR)))
}

pub fn days_later(day: Date, days: i32) -> Date {
    day.saturating_add(days.clamp(-30 * FAR, 30 * FAR).days())
}

/// Moves a day by days or, as in `2w` and `3m`, by weeks or months. None for
/// anything that is no such period.
pub fn moved(day: Date, period: &str, sign: i32) -> Option<Date> {
    let digits = period.trim_end_matches(['d', 'w', 'm']);
    let n = sign * i32::from(digits.parse::<u16>().ok()?);
    match &period[digits.len()..] {
        "" | "d" => Some(days_later(day, n)),
        "w" => Some(days_later(day, 7 * n)),
        "m" => Some(months_later(day, n)),
        _ => None,
    }
}

pub fn days_between(from: Date, to: Date) -> i32 {
    from.duration_until(to).as_hours() as i32 / 24
}

pub fn months_between(from: Date, to: Date) -> i32 {
    i32::from(to.year() - from.year()) * 12 + i32::from(to.month() - from.month())
}

pub fn month(day: Date) -> String {
    day.strftime("%Y-%m").to_string()
}

/// The day it is here at that moment.
pub fn day_of(at: Timestamp) -> Date {
    at.to_zoned_datetime(TimeZone::system()).date()
}

/// The moment a day begins here.
pub fn start_of(day: Date) -> Timestamp {
    day.to_zoned_datetime(TimeZone::system()).map_or(Timestamp::UNIX_EPOCH, |at| at.timestamp())
}

/// The day `day` of a month, or its last one.
fn on(month: Date, day: i8) -> Date {
    let first = month.first_of_month();
    days_later(first, i32::from(day.clamp(1, first.days_in_month())) - 1)
}

/// How long something may be late before it counts as skipped.
const GRACE: i32 = 10;

/// The regular day after a payment. One for the first can be booked on the
/// 30th, so the month follows from the nearest fitting day, not from the month
/// of that booking.
fn after(last: Date, day: i8, every: i32) -> Date {
    let about = months_later(last, every);
    let near = [-1, 0, 1].map(|m| on(months_later(about.first_of_month(), m), day));
    near.into_iter().min_by_key(|d| days_between(about, *d).abs()).unwrap_or(about)
}

/// The regular day on which something that comes every few months is due next.
/// It lies in the past while the payment is late.
pub fn next_due(last: Date, day: i8, every: i32, today: Date) -> Date {
    not_before(days_later(today, -GRACE), after(last, day, every), day, every)
}

/// The first day from `start` on of something that comes every few months.
fn not_before(start: Date, first: Date, day: i8, every: i32) -> Date {
    // At most one is left to add, however long ago the first was.
    let rounds = (months_between(first, start) / every).max(0);
    let next = on(months_later(first.first_of_month(), rounds * every), day);
    if next < start { on(months_later(next.first_of_month(), every), day) } else { next }
}

/// Whether the payment after the last one never came.
pub fn is_missed(last: Date, day: i8, every: i32, today: Date) -> bool {
    after(last, day, every) < days_later(today, -GRACE)
}

/// Whether a day lies whole rounds before or after another of something that
/// comes every few months.
pub fn in_step(day: Date, known: Date, every: i32) -> bool {
    let apart = months_between(known, day);
    (apart - 1..=apart + 1).any(|n| n % every == 0 && days_between(months_later(known, n), day).abs() <= GRACE)
}

/// The month of the regular day a payment belongs to, which is the one before
/// for a payment that is a few days late.
pub fn month_due(paid: Date, day: i8) -> String {
    let last = on(months_later(paid.first_of_month(), -1), day);
    let late = paid < on(paid, day) && days_between(last, paid) <= GRACE;
    month(if late { last } else { paid })
}

/// The next date of something that began in a month and has not come yet.
pub fn first_due(first: Date, day: i8, every: i32, today: Date) -> Date {
    not_before(today, first, day, every)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn the_next_date_keeps_its_day() {
        assert_eq!(next_due(date(2026, 11, 2), 1, 1, date(2026, 11, 20)), date(2026, 12, 1));
        assert_eq!(next_due(date(2026, 11, 30), 1, 1, date(2026, 12, 5)), date(2027, 1, 1));
    }

    #[test]
    fn far_away_is_the_end_of_the_calendar() {
        assert_eq!((months_later(date(2026, 1, 1), i32::MAX), days_later(date(2026, 1, 1), i32::MIN)), (Date::MAX, Date::MIN));
    }

    #[test]
    fn the_31st_falls_back_in_short_months() {
        assert_eq!(next_due(date(2027, 1, 31), 31, 1, date(2027, 2, 3)), date(2027, 2, 28));
    }

    #[test]
    fn a_late_payment_keeps_its_day_and_a_skipped_one_comes_next_time() {
        let late = date(2026, 12, 18);
        assert_eq!((next_due(date(2026, 11, 15), 15, 1, late), is_missed(date(2026, 11, 15), 15, 1, late)), (date(2026, 12, 15), false));
        let skipped = date(2026, 11, 28);
        assert_eq!((next_due(date(2026, 10, 15), 15, 1, skipped), is_missed(date(2026, 10, 15), 15, 1, skipped)), (date(2026, 12, 15), true));
    }

    #[test]
    fn without_a_booking_it_is_the_next_such_day() {
        assert_eq!(first_due(date(2026, 12, 1), 5, 1, date(2026, 12, 22)), date(2027, 1, 5));
        assert_eq!(first_due(date(2026, 12, 1), 28, 1, date(2026, 12, 22)), date(2026, 12, 28));
    }

    #[test]
    fn a_late_payment_belongs_to_the_month_it_was_due_in() {
        assert_eq!(month_due(date(2026, 11, 2), 31), "2026-10");
        assert_eq!(month_due(date(2026, 12, 1), 31), "2026-11");
        assert_eq!(month_due(date(2026, 11, 1), 1), "2026-11");
        assert_eq!(month_due(date(2026, 11, 3), 5), "2026-11");
    }

    #[test]
    fn a_day_is_in_step_when_whole_rounds_lie_between() {
        let known = date(2026, 10, 31);
        for (day, every, fits) in [
            (date(2026, 12, 1), 1, true),
            (date(2026, 9, 22), 1, true),
            (date(2026, 12, 14), 1, false),
            (date(2027, 1, 29), 3, true),
            (date(2026, 11, 30), 3, false),
            (date(2025, 10, 27), 12, true),
        ] {
            assert_eq!(in_step(day, known, every), fits, "{day} every {every}");
        }
    }

    #[test]
    fn the_next_date_is_the_first_one_of_its_rhythm_however_long_it_is_ago() {
        let today = date(2026, 12, 22);
        for (first, every) in [(date(-9999, 1, 1), 1), (date(-9999, 1, 1), 7), (date(1900, 5, 31), 12), (date(2025, 12, 1), 12), (date(2027, 6, 30), 3)] {
            for day in [1, 21, 22, 31] {
                let mut rhythm = (0..).map(|n| on(months_later(first.first_of_month(), n * every), day));
                assert_eq!(first_due(first, day, every, today), rhythm.find(|next| *next >= today).unwrap(), "{first} {every} {day}");
            }
        }
    }

    #[test]
    fn a_notice_of_a_whole_year_counts() {
        let end = date(2027, 12, 31);
        assert_eq!(moved(end, "365d", -1), Some(date(2026, 12, 31)));
        assert_eq!(moved(end, "300w", -1), Some(date(2022, 4, 1)));
        assert_eq!(moved(end, "70000d", -1), None);
    }

    #[test]
    fn a_yearly_one_without_a_booking_keeps_its_month() {
        assert_eq!(first_due(date(2019, 3, 1), 9, 12, date(2026, 12, 22)), date(2027, 3, 9));
    }
}

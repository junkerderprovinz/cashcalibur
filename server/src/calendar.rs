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

pub fn days_between(from: Date, to: Date) -> i32 {
    from.duration_until(to).as_hours() as i32 / 24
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

/// When something that comes every few months is due next.
pub fn next_due(last: Option<Date>, day: i8, every: i32, today: Date) -> Date {
    let Some(last) = last else {
        let here = on(today, day);
        return if here >= today { here } else { on(months_later(today.first_of_month(), 1), day) };
    };
    // A payment for the first can be booked on the 30th, so the month follows
    // from the nearest fitting day, not from the month of the last booking.
    let about = months_later(last, every);
    let near = [-1, 0, 1].map(|m| on(months_later(about.first_of_month(), m), day));
    let mut next = near.into_iter().min_by_key(|d| days_between(about, *d).abs()).unwrap_or(about);
    while next < days_later(today, -GRACE) {
        next = on(months_later(next.first_of_month(), every), day);
    }
    next.max(today)
}

/// The next date of something that began in a month and has not come yet.
pub fn first_due(first: Date, day: i8, every: i32, today: Date) -> Date {
    let mut next = on(first, day);
    while next < today {
        next = on(months_later(next.first_of_month(), every), day);
    }
    next
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn the_next_date_keeps_its_day() {
        assert_eq!(next_due(Some(date(2026, 11, 2)), 1, 1, date(2026, 11, 20)), date(2026, 12, 1));
        assert_eq!(next_due(Some(date(2026, 11, 30)), 1, 1, date(2026, 12, 5)), date(2027, 1, 1));
    }

    #[test]
    fn far_away_is_the_end_of_the_calendar() {
        assert_eq!((months_later(date(2026, 1, 1), i32::MAX), days_later(date(2026, 1, 1), i32::MIN)), (Date::MAX, Date::MIN));
    }

    #[test]
    fn the_31st_falls_back_in_short_months() {
        assert_eq!(next_due(Some(date(2027, 1, 31)), 31, 1, date(2027, 2, 3)), date(2027, 2, 28));
    }

    #[test]
    fn a_late_payment_is_expected_today_and_a_skipped_one_next_time() {
        assert_eq!(next_due(Some(date(2026, 11, 15)), 15, 1, date(2026, 12, 18)), date(2026, 12, 18));
        assert_eq!(next_due(Some(date(2026, 10, 15)), 15, 1, date(2026, 11, 28)), date(2026, 12, 15));
    }

    #[test]
    fn without_a_booking_it_is_the_next_such_day() {
        assert_eq!(next_due(None, 5, 1, date(2026, 12, 22)), date(2027, 1, 5));
        assert_eq!(next_due(None, 28, 1, date(2026, 12, 22)), date(2026, 12, 28));
    }

    #[test]
    fn a_yearly_one_without_a_booking_keeps_its_month() {
        assert_eq!(first_due(date(2019, 3, 1), 9, 12, date(2026, 12, 22)), date(2027, 3, 9));
    }
}

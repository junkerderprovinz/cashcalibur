//! Finds the day in a dictated sentence, as people say it in German or
//! English.

use jiff::civil::Date;

use crate::calendar::{days_later, months_later};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Day {
    #[default]
    Unsaid,
    On(Date),
    /// Something was said about it that is not understood here.
    Unclear,
}

const DAYS: &[(&str, i32)] = &[("heute", 0), ("today", 0), ("gestern", 1), ("yesterday", 1), ("vorgestern", 2), ("tonight", 0)];
const TIMES: &[&str] = &["früh", "morgen", "vormittag", "mittag", "nachmittag", "abend", "nacht", "morning", "afternoon", "evening", "night"];
const WEEKDAYS: &[&[&str]] = &[
    &["montag", "monday"],
    &["dienstag", "tuesday"],
    &["mittwoch", "wednesday"],
    &["donnerstag", "thursday"],
    &["freitag", "friday"],
    &["samstag", "sonnabend", "saturday"],
    &["sonntag", "sunday"],
];
const MONTHS: &[&[&str]] = &[
    &["januar", "jänner", "january"],
    &["februar", "february"],
    &["märz", "march"],
    &["april"],
    &["mai", "may"],
    &["juni", "june"],
    &["juli", "july"],
    &["august"],
    &["september"],
    &["oktober", "october"],
    &["november"],
    &["dezember", "december"],
];
const HOLIDAYS: &[&str] = &["heiligabend", "weihnachten", "silvester", "neujahr", "ostern", "pfingsten", "christmas", "easter", "wochenende", "weekend"];
const NUMBERS: &[&[&str]] = &[
    &["ein", "einem", "einer", "a", "one"],
    &["zwei", "two"],
    &["drei", "three"],
    &["vier", "four"],
    &["fünf", "five"],
    &["sechs", "six"],
    &["sieben", "seven"],
    &["acht", "eight"],
    &["neun", "nine"],
    &["zehn", "ten"],
];
const ORDINALS: &[&str] =
    &["ersten", "zweiten", "dritten", "vierten", "fünften", "sechsten", "siebten", "achten", "neunten", "zehnten", "elften", "zwölften", "zigsten"];
/// Words that say by themselves that it was not today, without saying when.
const SOME_TIME: &[&str] = &["vorvorgestern", "vortag", "neulich", "kürzlich", "letztens", "übermorgen", "recently", "tomorrow"];
const PERIODS: &[&str] = &[
    "tag",
    "tagen",
    "woche",
    "wochen",
    "wochenende",
    "monat",
    "monaten",
    "monats",
    "jahr",
    "jahren",
    "jahres",
    "day",
    "days",
    "week",
    "weeks",
    "weekend",
    "month",
    "months",
    "year",
    "years",
    "abend",
    "nacht",
    "night",
];
/// Words that go with the day behind them.
const LEADS: &[&str] =
    &["am", "an", "on", "vom", "den", "der", "in", "im", "letzten", "letzte", "letzter", "last", "vergangenen", "diesen", "this", "für", "for", "the"];

pub fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

/// Takes the words about the day out of a sentence, so that they do not end
/// up in a name.
pub fn take(words: &mut Vec<&str>, today: Date) -> Day {
    let mut said = Day::Unsaid;
    let mut i = 0;
    while i < words.len() {
        let Some((count, found)) = phrase(words, i, today) else {
            i += 1;
            continue;
        };
        let mut end = i + count;
        if words.get(end).is_some_and(|w| TIMES.contains(&bare(w).as_str())) {
            end += 1;
        }
        while i > 0 && LEADS.contains(&bare(words[i - 1]).as_str()) {
            i -= 1;
        }
        words.drain(i..end);
        said = match (said, found) {
            (Day::Unsaid, found) => found,
            // A weekday next to a date is the latest such day at first.
            (Day::On(a), Day::On(b)) if a.weekday() == b.weekday() => Day::On(a.min(b)),
            _ => Day::Unclear,
        };
    }
    said
}

/// What the words from `i` on say about the day, and how many of them do.
fn phrase(words: &[&str], i: usize, today: Date) -> Option<(usize, Day)> {
    let at = |n: usize| words.get(i + n).map(|w| bare(w)).unwrap_or_default();
    let (first, second, third) = (at(0), at(1), at(2));
    let ago = |days: i32| Day::On(days_later(today, -days));
    if (first.as_str(), second.as_str(), third.as_str()) == ("day", "before", "yesterday") {
        return Some((3, ago(2)));
    }
    if first == "this" && TIMES.contains(&second.as_str()) {
        return Some((2, ago(0)));
    }
    if let Some(found) = month_first(words, i, today) {
        return Some(found);
    }
    if let Some((_, days)) = DAYS.iter().find(|(day, _)| *day == first) {
        return Some((1, ago(*days)));
    }
    if ["vor", "anfang", "mitte", "ende"].contains(&first.as_str())
        && let Some(end) = (1..4).find(|n| PERIODS.contains(&at(*n).as_str()))
    {
        let days = span(&second, &third).filter(|_| first == "vor" && end == 2);
        return Some((end + 1, days.map_or(Day::Unclear, ago)));
    }
    if third == "ago" {
        return Some((3, span(&first, &second).map_or(Day::Unclear, ago)));
    }
    if vague(&first, &second) && month_first(words, i + 1, today).is_none() {
        return Some((2, Day::Unclear));
    }
    let led = |by: &[&str]| i > 0 && by.contains(&bare(words[i - 1]).as_str());
    if SOME_TIME.contains(&first.as_str())
        || first == "morgen" && !led(&["am", "diesen"])
        || first.ends_with("feiertag")
        || first.ends_with("weihnachtstag")
        || weekday(&first).is_none() && WEEKDAYS.iter().flat_map(|names| *names).any(|name| first.ends_with(name))
        || led(&["am", "vom"]) && ORDINALS.iter().any(|o| first.ends_with(o))
    {
        return Some((1, Day::Unclear));
    }
    if let Some(day) = weekday(&first) {
        return Some((1, ago((i32::from(today.weekday().to_monday_zero_offset()) - day + 6) % 7 + 1)));
    }
    date(words, i, today)
}

/// Words that say roughly when it was.
fn vague(first: &str, second: &str) -> bool {
    let begins = |starts: &[&str]| starts.iter().any(|s| first.starts_with(s));
    month(second).is_some() && (first.ends_with("ten") || ["im", "in", "on", "of", "am", "anfang", "mitte", "ende"].contains(&first))
        || PERIODS.contains(&second) && begins(&["letzt", "vorletzt", "vergangen", "vorig", "last"])
        || weekday(second).is_some() && begins(&["vorletzt", "nächst", "kommend", "next"])
        || first == "vor" && second == "kurzem"
        || HOLIDAYS.contains(&second) && ["an", "am", "vor", "nach", "at", "on"].contains(&first)
}

/// How many days "drei Wochen" are.
fn span(count: &str, unit: &str) -> Option<i32> {
    let days = match unit {
        "tag" | "tagen" | "day" | "days" => 1,
        "woche" | "wochen" | "week" | "weeks" => 7,
        _ => return None,
    };
    let count = count.parse().ok().or_else(|| place(NUMBERS, count).map(|n| i32::from(n) + 1));
    count.filter(|n| (0..100).contains(n)).map(|n| n * days)
}

fn place(names: &[&[&str]], word: &str) -> Option<i8> {
    (0..).zip(names).find(|(_, names)| names.contains(&word)).map(|(n, _)| n)
}

fn month(word: &str) -> Option<i16> {
    place(MONTHS, word).map(|n| i16::from(n) + 1)
}

/// The weekday, counted from Monday, also in a word such as "Freitagabend".
fn weekday(word: &str) -> Option<i32> {
    let begins = |name: &&str| word.strip_prefix(*name).is_some_and(|rest| rest.is_empty() || TIMES.contains(&rest));
    (0..).zip(WEEKDAYS).find(|(_, names)| names.iter().any(begins)).map(|(n, _)| n)
}

/// The number in a word such as "20th".
fn ordinal(word: &str) -> Option<i16> {
    ["st", "nd", "rd", "th"].iter().find_map(|ending| word.strip_suffix(ending))?.parse().ok()
}

fn year(word: Option<&&str>) -> Option<i16> {
    bare(word?).parse().ok().filter(|y| (1900..2100).contains(y))
}

/// Whether nothing at `i` could make a sum of the number before it.
fn closes(words: &[&str], i: usize) -> bool {
    words.get(i).is_none_or(|w| ["at", "for", "from", "in"].contains(&bare(w).as_str()))
}

/// A date such as "December 20th" or "March 3, 2025". A number that stands
/// before something else may be a sum.
fn month_first(words: &[&str], i: usize, today: Date) -> Option<(usize, Day)> {
    let month = month(&bare(words.get(i)?))?;
    let word = bare(words.get(i + 1)?);
    let year = year(words.get(i + 2));
    let day = ordinal(&word).or_else(|| word.parse().ok().filter(|_| year.is_some() || closes(words, i + 2)))?;
    Some((2 + usize::from(year.is_some()), on(day, Some(month), year, today)?))
}

/// A date such as "20. Dezember", "20.12." or, after "am", just "20.".
fn date(words: &[&str], i: usize, today: Date) -> Option<(usize, Day)> {
    let numbers = |n: usize| -> Vec<i16> {
        let word = words.get(i + n).map(|w| w.trim_end_matches([',', '!'])).unwrap_or_default();
        if let Some(day) = ordinal(word) {
            return vec![day];
        }
        word.split('.').filter(|p| !p.is_empty()).map(str::parse).collect::<Result<_, _>>().unwrap_or_default()
    };
    let dotted = |n: usize| words.get(i + n).is_some_and(|w| w.trim_end_matches(',').ends_with('.'));
    let led = i > 0 && ["am", "vom", "den", "on"].contains(&bare(words[i - 1]).as_str());
    let of = usize::from(words.get(i + 1).is_some_and(|w| bare(w) == "of"));
    let named = words.get(i + 1 + of).and_then(|w| month(&bare(w)));
    let year = year(words.get(i + 2 + of));
    let nth = ordinal(&bare(words[i])).is_some() && closes(words, i + 1);
    let after_on = words[..i].iter().rev().map(|w| bare(w)).find(|w| w != "the").is_some_and(|w| w == "on");
    let (here, next) = (numbers(0), numbers(1));
    let (count, day, month, year) = match (&here[..], &next[..], named) {
        (&[day], _, Some(month)) => (2 + of + usize::from(year.is_some()), day, Some(month), year),
        (&[day], &[month], _) if dotted(0) && dotted(1) => (2, day, Some(month), None),
        (&[day], ..) if dotted(0) && led || nth && after_on => (1, day, None, None),
        (&[day, month], ..) if dotted(0) || led => (1, day, Some(month), None),
        (&[day, month, year], ..) => (1, day, Some(month), Some(if year < 100 { 2000 + year } else { year })),
        _ => return None,
    };
    Some((count, on(day, month, year, today)?))
}

/// The latest such day until today, or None if the numbers are none of a date.
fn on(day: i16, month: Option<i16>, year: Option<i16>, today: Date) -> Option<Day> {
    if !(1..=31).contains(&day) || month.is_some_and(|m| !(1..=12).contains(&m)) {
        return None;
    }
    let past = |year: i16, month: i16| Date::new(year, month as i8, day as i8).ok().filter(|d| *d <= today);
    let found = match (month, year) {
        (Some(month), Some(year)) => past(year, month),
        (Some(month), None) => past(today.year(), month).or_else(|| past(today.year() - 1, month)),
        (None, _) => (0..3).map(|back| months_later(today.first_of_month(), -back)).find_map(|m| past(m.year(), m.month().into())),
    };
    Some(found.map_or(Day::Unclear, Day::On))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    /// The day of a sentence said on Friday the 25th of December 2026, and what is left of it.
    fn taken(sentence: &str) -> (Day, String) {
        let mut words = sentence.split_whitespace().collect();
        let day = take(&mut words, date(2026, 12, 25));
        (day, words.join(" "))
    }

    #[test]
    fn a_day_is_found_as_people_say_it() {
        for (said, year, month, day) in [
            ("Rewe heute", 2026, 12, 25),
            ("Rewe gestern Abend", 2026, 12, 24),
            ("vor drei Tagen Rewe", 2026, 12, 22),
            ("vor 3 Tagen Rewe", 2026, 12, 22),
            ("Rewe vor einer Woche", 2026, 12, 18),
            ("two weeks ago Rewe", 2026, 12, 11),
            ("Rewe am Montag", 2026, 12, 21),
            ("letzten Freitag Rewe", 2026, 12, 18),
            ("Rewe am Donnerstagabend", 2026, 12, 24),
            ("Rewe diesen Montag", 2026, 12, 21),
            ("heute Morgen Rewe", 2026, 12, 25),
            ("am 20. Dezember Rewe", 2026, 12, 20),
            ("Rewe am 28. Dezember", 2025, 12, 28),
            ("Rewe am 3. März 2025", 2025, 3, 3),
            ("Rewe am 20.12.", 2026, 12, 20),
            ("Rewe am 20.12", 2026, 12, 20),
            ("Rewe vom 1.2.26", 2026, 2, 1),
            ("am 20. 11. Rewe", 2026, 11, 20),
            ("am 20. Rewe", 2026, 12, 20),
            ("am 31. Rewe", 2026, 10, 31),
            ("Rewe am Freitag, den 4. Dezember", 2026, 12, 4),
            ("Tesco on Friday", 2026, 12, 18),
            ("Tesco the day before yesterday", 2026, 12, 23),
            ("Tesco this morning", 2026, 12, 25),
            ("Tesco on 20 December", 2026, 12, 20),
            ("Tesco on the 20th of December", 2026, 12, 20),
            ("Tesco on 3rd March 2025", 2025, 3, 3),
            ("Tesco on December 20th", 2026, 12, 20),
            ("Tesco on March 3, 2025", 2025, 3, 3),
            ("Tesco on December 20", 2026, 12, 20),
            ("Tesco on the 31st", 2026, 10, 31),
        ] {
            let shop = if said.contains("Tesco") { "Tesco" } else { "Rewe" };
            assert_eq!(taken(said), (Day::On(date(year, month, day)), shop.into()), "{said}");
        }
    }

    #[test]
    fn a_day_that_is_only_roughly_named_is_unclear() {
        for said in [
            "letzte Woche",
            "am Wochenende",
            "vor ein paar Tagen",
            "vor einem Monat",
            "Anfang November",
            "am dritten Dezember",
            "Freitag letzter Woche",
            "vorletzten Freitag",
            "Montag vor zwei Wochen",
            "am 31. Februar",
            "vor kurzem",
            "Anfang der Woche",
            "Ende des Monats",
            "letzte Nacht",
            "morgen",
            "am Ostermontag",
            "am ersten Weihnachtsfeiertag",
            "am Zwanzigsten",
            "an Heiligabend",
            "last night",
            "in December",
        ] {
            assert_eq!(taken(&format!("Rewe {said}")), (Day::Unclear, "Rewe".into()), "{said}");
        }
    }

    #[test]
    fn a_sum_behind_a_month_is_no_day_of_it() {
        assert_eq!(taken("Rewe im Dezember 12 €"), (Day::Unclear, "Rewe 12 €".into()));
    }

    #[test]
    fn sums_and_names_are_no_day() {
        for said in [
            "12.50 € bei Rewe",
            "Gehalt für November",
            "1.200 € Miete",
            "vor allem Brot",
            "die letzten Kekse",
            "beim Bäcker am Morgen",
            "am Weihnachtsmarkt",
            "at the 5th Avenue Deli",
        ] {
            assert_eq!(taken(said), (Day::Unsaid, said.into()));
        }
    }
}

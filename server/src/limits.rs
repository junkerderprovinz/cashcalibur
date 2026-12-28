//! How much a change may carry. All of it lies far above what a household
//! needs, and keeps one request from holding the database for minutes.

use std::ops::RangeInclusive;

use jiff::civil::Date;
use serde_json::Value;

use crate::calendar;
use crate::error::{Error, Result};

/// The same as in the schema, in cents.
pub const LARGEST: i64 = 10_000_000_000_000;
pub const LONGEST_NAME: usize = 200;
const LONGEST_TEXT: usize = 2_000;
pub const LONGEST_NOTE: usize = 20_000;
/// Of the payee and the purpose in a statement.
pub const LONGEST_PAYEE: usize = 500;
pub const LONGEST_PURPOSE: usize = LONGEST_TEXT;
const MOST: usize = 1_000;
/// Somebody can pick all bookings of many years.
const MOST_BOOKINGS: usize = 100_000;
const MOST_COMMANDS: usize = 500;
const MOST_WORDS: usize = 100;
const YEARS: RangeInclusive<i16> = 1900..=2999;

/// Looks through a command, and those in it, for more than anybody needs.
pub fn check(command: &Value) -> Result {
    look("", command, &mut 0)
}

fn look(field: &str, value: &Value, commands: &mut usize) -> Result {
    match value {
        Value::Number(n) if n.as_f64().is_some_and(|n| n.abs() > LARGEST as f64) => Err(Error::Invalid("amount_too_large")),
        Value::String(text) => within(
            text,
            match field {
                "note" | "notice" => LONGEST_NOTE,
                "art" | "hue" | "sort" | "kind" | "bank" => LONGEST_NAME,
                _ => LONGEST_TEXT,
            },
        ),
        Value::Array(list) => {
            if list.len() > if field == "ids" { MOST_BOOKINGS } else { MOST } {
                return Err(Error::Invalid("too_many"));
            }
            list.iter().try_for_each(|one| look(field, one, commands))
        }
        Value::Object(fields) => {
            *commands += usize::from(fields.contains_key("do"));
            if *commands > MOST_COMMANDS {
                return Err(Error::Invalid("too_many"));
            }
            // Pictures have a limit of their own, and settings are up to the page.
            let mut rest = fields.iter().filter(|(name, _)| !["photo", "image", "patch"].contains(&name.as_str()));
            rest.try_for_each(|(name, value)| look(name, value, commands))
        }
        _ => Ok(()),
    }
}

fn within(text: &str, most: usize) -> Result {
    if text.chars().count() > most { Err(Error::Invalid("text_too_long")) } else { Ok(()) }
}

/// A name somebody has typed, without the space around it.
pub fn name(typed: &str) -> Result<&str> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(Error::Invalid("name_missing"));
    }
    short(name)?;
    Ok(name)
}

/// A text as long as a name.
pub fn short(text: &str) -> Result {
    within(text, LONGEST_NAME)
}

/// The start of what a bank or a file says, which may be far longer than anybody
/// writes.
pub fn cut(text: &str, most: usize) -> &str {
    text.char_indices().nth(most).map_or(text, |(end, _)| &text[..end])
}

/// The words by which bookings find their rule or collection.
pub fn words(typed: &[String]) -> Result<Vec<String>> {
    let words: Vec<String> = typed.iter().map(|w| w.trim().to_owned()).filter(|w| !w.is_empty()).collect();
    if words.len() > MOST_WORDS {
        return Err(Error::Invalid("too_many_words"));
    }
    words.iter().try_for_each(|word| short(word))?;
    Ok(words)
}

pub fn day(day: Date) -> Result<Date> {
    if YEARS.contains(&day.year()) { Ok(day) } else { Err(Error::Invalid("day_unknown")) }
}

pub fn written_day(text: &str) -> Result {
    let known = text.parse().ok().filter(|day: &Date| day.to_string() == text);
    day(known.ok_or(Error::Invalid("day_unknown"))?)?;
    Ok(())
}

/// A month as in `2026-12`.
pub fn month(text: &str) -> Result {
    let first = format!("{text}-01").parse().ok().filter(|day| calendar::month(*day) == text && YEARS.contains(&day.year()));
    if first.is_some() { Ok(()) } else { Err(Error::Invalid("month_unknown")) }
}

/// The last month of something. It is empty for a loan that is never paid off.
pub fn end(text: &str) -> Result {
    if text.is_empty() { Ok(()) } else { month(text) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_is_cut_between_two_characters() {
        assert_eq!((cut("Bäcker", 2), cut("Bäcker", 6)), ("Bä", "Bäcker"));
    }
}

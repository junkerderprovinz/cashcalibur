//! What a booking says without what is nobody's business outside.

use std::collections::HashSet;

use rusqlite::Connection;

use crate::error::Result;
use crate::payee::words;

/// How many digits a number in a name may have before it could be one of an
/// account.
pub const DIGITS: usize = 5;

/// A date in three parts or two years next to each other have as many.
const IN_GROUPS: usize = 8;

pub struct Plain {
    /// The names of the people who use the app, word by word and also as in
    /// "Linas Fahrrad".
    people: HashSet<String>,
}

impl Plain {
    pub fn new(db: &Connection) -> Result<Plain> {
        let mut read = db.prepare("SELECT name FROM person UNION SELECT CAST(coalesce(value ->> 'name', '') AS TEXT) FROM pref WHERE key = 'me'")?;
        let names = read.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Plain { people: names.iter().flat_map(|n| words(n)).flat_map(|n| [format!("{n}s"), n]).collect() })
    }

    /// Leaves out account numbers, mail addresses and the names of the people
    /// here. Numbers with more than `digits` digits count as one of an account.
    pub fn text(&self, text: &str, digits: usize) -> String {
        let mut kept: Vec<&str> = vec![];
        let mut iban = false;
        // Where in a row of groups of digits it is, and how many it has had.
        let (mut start, mut row) = (0, 0);
        let mut words_left = text.split_whitespace().peekable();
        while let Some(word) = words_left.next() {
            let count = word.chars().filter(char::is_ascii_digit).count();
            let whole = word.trim_matches(['+', '(', ')']);
            let group = whole.trim_end_matches(|c: char| c.is_ascii_punctuation());
            if group.is_empty() || !group.bytes().all(|b| b.is_ascii_digit()) {
                row = 0;
            } else {
                start = if row == 0 { kept.len() } else { start };
                row += group.len();
            }
            // An IBAN is often written in groups of four.
            iban = begins_iban(word, words_left.peek()) || iban && word.len() <= 4 && count > 0;
            if !iban && count <= digits && !word.contains('@') && !words(word).iter().any(|w| self.people.contains(w)) {
                kept.push(word);
            }
            if row > IN_GROUPS {
                kept.truncate(start);
            }
            if group != whole {
                row = 0;
            }
        }
        kept.join(" ")
    }
}

fn begins_iban(word: &str, next: Option<&&str>) -> bool {
    let word = word.rsplit(':').next().unwrap_or(word);
    let (letters, digits) = word.split_at_checked(2).unwrap_or_default();
    // In small letters it could also be a word, unless the next group follows.
    let large = letters.chars().all(|c| c.is_ascii_uppercase());
    let followed = next.is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_alphanumeric()) && n.bytes().any(|b| b.is_ascii_digit()));
    (large || followed && letters.chars().all(|c| c.is_ascii_alphabetic()))
        && digits.len() >= 2
        && digits.chars().take(2).all(|c| c.is_ascii_digit())
        && matches!(word.len(), 4 | 15..)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_identifies_somebody_stays_here() {
        let plain = Plain { people: ["lina".into()].into() };
        for (text, expected) in [
            ("Rechnung 8102 an DE89 3704 0044 0532 0130 00 Danke", "Rechnung 8102 an Danke"),
            ("IBAN:DE89370400440532013000 Miete", "Miete"),
            ("Kto 0532013000 Lina, Geschenk", "Kto Geschenk"),
            ("PayPal lina@example.org Buch", "PayPal Buch"),
            ("Turm,Lina Miete", "Miete"),
            ("Karte 4111 1111 1111 1111, Danke", "Karte Danke"),
            ("an de89 3704 0044 0532 0130 00 Miete", "an Miete"),
            ("Tel. +49 170 1234567 Umzug", "Tel. Umzug"),
            ("Lauf am 24 12 2026 um 10 Uhr", "Lauf am 24 12 2026 um 10 Uhr"),
            ("Gate ab12 oben", "Gate ab12 oben"),
        ] {
            assert_eq!(plain.text(text, 5), expected);
        }
        assert_eq!(plain.text("Kann ich mir 100.000 € leisten?", 7), "Kann ich mir 100.000 € leisten?");
    }
}

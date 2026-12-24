//! What a booking says without what is nobody's business outside.

use rusqlite::Connection;

use crate::error::Result;

pub struct Plain {
    /// The names of the people who use the app, word by word.
    people: Vec<String>,
}

impl Plain {
    pub fn new(db: &Connection) -> Result<Plain> {
        let mut read = db.prepare("SELECT fold(name) FROM person")?;
        let names = read.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Plain { people: names.iter().flat_map(|n| n.split_whitespace()).map(str::to_owned).collect() })
    }

    /// Leaves out account numbers, mail addresses and the names of the people
    /// here. Numbers with more than `digits` digits count as one of an account.
    pub fn text(&self, text: &str, digits: usize) -> String {
        let mut kept: Vec<&str> = vec![];
        let mut iban = false;
        for word in text.split_whitespace() {
            let count = word.chars().filter(char::is_ascii_digit).count();
            // An IBAN is often written in groups of four.
            iban = begins_iban(word) || iban && word.len() <= 4 && count > 0;
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            if !iban && count <= digits && !word.contains('@') && !self.people.contains(&bare) {
                kept.push(word);
            }
        }
        kept.join(" ")
    }
}

fn begins_iban(word: &str) -> bool {
    let word = word.rsplit(':').next().unwrap_or(word);
    let (letters, digits) = word.split_at_checked(2).unwrap_or_default();
    letters.chars().all(|c| c.is_ascii_uppercase()) && digits.len() >= 2 && digits.chars().take(2).all(|c| c.is_ascii_digit()) && matches!(word.len(), 4 | 15..)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_identifies_somebody_stays_here() {
        let plain = Plain { people: vec!["lina".into()] };
        for (text, expected) in [
            ("Rechnung 8102 an DE89 3704 0044 0532 0130 00 Danke", "Rechnung 8102 an Danke"),
            ("IBAN:DE89370400440532013000 Miete", "Miete"),
            ("Kto 0532013000 Lina, Geschenk", "Kto Geschenk"),
            ("PayPal lina@example.org Buch", "PayPal Buch"),
        ] {
            assert_eq!(plain.text(text, 5), expected);
        }
        assert_eq!(plain.text("Kann ich mir 100.000 € leisten?", 7), "Kann ich mir 100.000 € leisten?");
    }
}

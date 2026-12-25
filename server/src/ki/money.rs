//! Writes sums the way the answer needs them, and finds them again in it.

use crate::import::cents;

pub struct Money {
    pub currency: String,
    pub german: bool,
}

impl Money {
    pub fn text(&self, cents: i64) -> String {
        let (whole, part) = (cents.abs() / 100, cents.abs() % 100);
        let digits = whole.to_string();
        let (thousands, decimals) = if self.german { ('.', ',') } else { (',', '.') };
        let mut text = String::from(if cents < 0 { "-" } else { "" });
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                text.push(thousands);
            }
            text.push(digit);
        }
        format!("{text}{decimals}{part:02} {}", self.sign())
    }

    fn sign(&self) -> &str {
        if self.currency == "EUR" { "€" } else { &self.currency }
    }

    /// Every sum in a text, without its sign.
    pub fn sums(&self, text: &str) -> Vec<i64> {
        let between = |c: char| c.is_whitespace() || matches!(c, '/' | '\u{2013}' | '\u{2014}');
        let words: Vec<&str> = text.split(between).filter(|w| !w.is_empty()).collect();
        let number = |w: &str| w.starts_with(|c: char| c.is_ascii_digit() || c == '-').then(|| cents(w)).flatten();
        let mut sums = vec![];
        for (i, word) in words.iter().enumerate() {
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '€' && c != '-');
            let names = |w: &str| w == self.sign() || w == self.currency || self.currency == "EUR" && w.to_lowercase().starts_with("euro");
            let glued = bare.strip_prefix(self.sign()).or_else(|| bare.strip_suffix(self.sign()));
            if let Some(sum) = glued.and_then(number) {
                sums.push(sum);
            } else if i > 0 && (names(bare) || glued.is_some_and(|rest| rest.starts_with('-'))) {
                sums.extend(number(words[i - 1].trim_start_matches(|c: char| !c.is_ascii_digit() && c != '-')));
            }
        }
        sums.into_iter().map(i64::abs).collect()
    }

    /// Whether a text only names sums that are known, exactly or rounded to
    /// whole ones.
    pub fn knows(&self, known: &[i64], text: &str) -> bool {
        let same = |sum: i64, k: i64| k == sum || sum % 100 == 0 && (k - sum).abs() < 100;
        self.sums(text).into_iter().all(|sum| known.iter().any(|k| same(sum, k.abs())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EURO: fn(bool) -> Money = |german| Money { currency: "EUR".into(), german };

    #[test]
    fn sums_are_written_as_the_language_has_them() {
        assert_eq!(EURO(true).text(123_456_789), "1.234.567,89 €");
        assert_eq!(EURO(false).text(-1205), "-12.05 €");
        assert_eq!(Money { currency: "CHF".into(), german: true }.text(100), "1,00 CHF");
    }

    #[test]
    fn sums_are_found_in_a_sentence() {
        assert_eq!(EURO(true).sums("Im Dezember 2026 waren es 1.234,50 €, sonst 80 Euro (etwa 40€)."), [123_450, 8000, 4000]);
        assert_eq!(EURO(false).sums("You spent €12.50 on 3 trips."), [1250]);
        assert_eq!(EURO(true).sums("9.999,99 €/Jahr, 50€/Monat oder ein 7 €-Abo"), [999_999, 5000, 700]);
    }

    #[test]
    fn a_sum_nobody_worked_out_stands_out() {
        assert!(EURO(true).knows(&[12_345], "Es sind 123 €, genau 123,45 €."));
        assert!(!EURO(true).knows(&[12_345], "Im Jahr sind das 1.481,40 €."));
    }
}

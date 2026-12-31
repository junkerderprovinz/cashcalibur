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

    /// The sign the page shows for it, so that an example tapped there is understood.
    fn sign(&self) -> &str {
        match self.currency.as_str() {
            "EUR" => "€",
            "USD" => "$",
            "GBP" => "£",
            "AUD" => "AU$",
            "BRL" => "R$",
            "CAD" => "CA$",
            "NZD" => "NZ$",
            code => code,
        }
    }

    /// What the page may show for it, in German and in English.
    fn signs(&self) -> [&str; 2] {
        match self.currency.as_str() {
            "USD" => ["$", "US$"],
            "AUD" => ["AU$", "A$"],
            _ => [self.sign(); 2],
        }
    }

    /// Every sum in a text, without its sign. A number is one when the currency
    /// stands right before or behind it, as in "€ 9", "9€/Jahr" or "9-Euro-Ticket".
    pub fn sums(&self, text: &str) -> Vec<i64> {
        let mut sums = vec![];
        let mut rest = text;
        while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
            let (before, number) = rest.split_at(start);
            let end = number.find(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | ',')).unwrap_or(number.len());
            let (number, after) = number.split_at(end);
            let before = before.trim_end();
            let leads =
                self.signs().iter().any(|sign| before.ends_with(sign)) || self.is_name(before.rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or_default());
            let behind = after.trim_start_matches(|c: char| c.is_whitespace() || c == '-');
            let word = behind.split(|c: char| !c.is_alphabetic()).next().unwrap_or_default();
            let follows = if self.is_name(word) { Some(&behind[word.len()..]) } else { self.signs().iter().find_map(|sign| behind.strip_prefix(sign)) };
            if leads || follows.is_some() {
                sums.extend(cents(number.trim_end_matches(['.', ','])));
            }
            // Behind a sum that has its sign, the next one belongs to the next sum.
            rest = follows.filter(|_| !leads).unwrap_or(after);
        }
        sums
    }

    /// Whether a word is the currency written out.
    pub fn is_name(&self, word: &str) -> bool {
        word.eq_ignore_ascii_case(&self.currency) || self.currency == "EUR" && ["euro", "euros"].contains(&word.to_lowercase().as_str())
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
        assert_eq!(EURO(true).sums("9.999,99 €/Jahr, 50€/Monat oder ein 7€-Abo"), [999_999, 5000, 700]);
        assert_eq!(EURO(true).sums("Statt € 12,50 sind es EUR 9.999,99 für 30 Tage mit dem 49-Euro-Ticket"), [1250, 999_999, 4900]);
        assert_eq!(EURO(true).sums("Am 20.12. waren es 12 € bei 30 Einkäufen, dazu 10\u{2013}15 €"), [1200, 1500]);
        assert_eq!(Money { currency: "CHF".into(), german: true }.sums("CHF 80.\u{2013} und 1.200 CHF, nicht 7 €"), [8000, 120_000]);
        assert_eq!(Money { currency: "USD".into(), german: false }.sums("$12.50 for lunch, 1,200 USD in all, not 7 €"), [1250, 120_000]);
    }

    #[test]
    fn a_sum_is_found_with_the_sign_of_either_language() {
        for (currency, text) in [("AUD", "AU$ 12, A$12 and 12 A$"), ("USD", "$12, US$12 and 12 US$")] {
            assert_eq!(Money { currency: currency.into(), german: false }.sums(text), [1200, 1200, 1200], "{currency}");
        }
    }

    #[test]
    fn a_sum_nobody_worked_out_stands_out() {
        assert!(EURO(true).knows(&[12_345], "Es sind 123 €, genau 123,45 €."));
        assert!(!EURO(true).knows(&[12_345], "Im Jahr sind das 1.481,40 €."));
    }
}

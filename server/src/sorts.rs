//! What an account is in everyday words, such as a credit card or a fixed term
//! deposit. Each sort belongs to one of the kinds everything else goes by.

use crate::error::{Error, Result};

const KINDS: [(&str, &str); 20] = [
    ("giro", "giro"),
    ("gemeinschaft", "giro"),
    ("geschaeft", "giro"),
    ("kinder", "giro"),
    ("kreditkarte", "giro"),
    ("guthabenkarte", "giro"),
    ("online", "giro"),
    ("bargeld", "bar"),
    ("tagesgeld", "sparen"),
    ("festgeld", "sparen"),
    ("sparkonto", "sparen"),
    ("sparbuch", "sparen"),
    ("bausparen", "sparen"),
    ("vl", "sparen"),
    ("depot", "depot"),
    ("rente", "sparen"),
    ("leben", "sparen"),
    ("kaution", "sparen"),
    ("verliehen", "sparen"),
    ("sonstiges", "bar"),
];

/// What makes the sort plain in a name, the first that fits. The web client
/// goes by the same words.
const WORDS: [(&str, &[&str]); 18] = [
    ("guthabenkarte", &["guthabenkarte", "prepaid"]),
    ("kreditkarte", &["kreditkarte", "credit card", "american express"]),
    ("online", &["paypal", "skrill"]),
    ("bausparen", &["bauspar"]),
    ("festgeld", &["festgeld", "termingeld"]),
    ("tagesgeld", &["tagesgeld"]),
    ("kaution", &["kaution"]),
    ("vl", &["vermögenswirksam"]),
    ("rente", &["altersvorsorge", "riester", "rürup"]),
    ("leben", &["lebensversicherung"]),
    ("verliehen", &["verliehen"]),
    ("depot", &["depot"]),
    ("sparbuch", &["sparbuch"]),
    ("sparkonto", &["spar", "rücklage", "notgroschen"]),
    ("geschaeft", &["geschäftskonto"]),
    ("gemeinschaft", &["gemeinschaftskonto"]),
    ("kinder", &["kinderkonto", "taschengeld"]),
    ("giro", &["giro"]),
];

pub fn kind_of(sort: &str) -> Result<&'static str> {
    KINDS.iter().find(|(s, _)| *s == sort).map(|(_, kind)| *kind).ok_or(Error::Invalid("sort_unknown"))
}

/// The sort a name makes plain. A Sparkasse or a Sparda-Bank does not make it
/// savings, and the money beside a depot is not in it.
fn guess(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase().replace("bausparkasse", "bauspar").replace("sparkasse", "").replace("sparda", "");
    let fits = |(sort, words): &&(&str, &[&str])| words.iter().any(|w| name.contains(w)) && !(*sort == "depot" && name.contains("verrechnung"));
    WORDS.iter().find(fits).map(|(sort, _)| *sort)
}

pub fn guessed_kind(name: &str) -> Option<&'static str> {
    guess(name).and_then(|sort| kind_of(sort).ok())
}

/// What somebody or a bank has said, or what the name makes plain where that
/// goes with the kind.
pub fn of(said: Option<String>, name: &str, kind: &str) -> Option<String> {
    said.or_else(|| guess(name).filter(|sort| kind_of(sort).is_ok_and(|k| k == kind)).map(str::to_owned))
}

/// How well money can be spent from an account, the best first. None is for
/// what never pays for the everyday, such as a credit card, which only owes.
pub fn everyday(kind: &str, sort: Option<&str>) -> Option<u8> {
    match sort.unwrap_or(kind) {
        "giro" | "gemeinschaft" => Some(0),
        "geschaeft" | "guthabenkarte" | "online" => Some(1),
        "bar" | "bargeld" | "sonstiges" | "sparen" | "tagesgeld" | "sparkonto" | "sparbuch" => Some(2),
        _ => None,
    }
}

/// Savings that cannot simply be taken back.
pub fn tied(sort: Option<&str>) -> bool {
    matches!(sort, Some("rente" | "leben" | "kaution" | "verliehen"))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_name_makes_the_sort_plain() {
        let names: BTreeMap<String, Option<String>> = serde_json::from_str(include_str!("../tests/account-names.json")).unwrap();
        for (name, sort) in names {
            assert_eq!(guess(&name), sort.as_deref(), "{name}");
        }
    }

    #[test]
    fn every_guess_has_a_kind() {
        assert!(WORDS.iter().all(|(sort, _)| kind_of(sort).is_ok()));
    }
}

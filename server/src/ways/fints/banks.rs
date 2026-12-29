//! The banks to pick from.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::import::{self, room::MOST_DECODED};

/// Made from the list of bank codes the Bundesbank publishes, which has no
/// FinTS addresses. Those only come with a product registration.
const SHIPPED: &str = include_str!("banks.csv");

/// The list of the Deutsche Kreditwirtschaft, for the addresses.
const OWN: &str = "fints-banks.csv";

#[derive(Clone, Deserialize)]
pub struct Bank {
    #[serde(rename = "BLZ")]
    pub code: String,
    #[serde(rename = "BIC", default)]
    pub bic: String,
    #[serde(rename = "Institut", default)]
    pub name: String,
    #[serde(rename = "Ort", default)]
    pub city: String,
    #[serde(rename = "PIN/TAN-Zugang URL", default)]
    pub address: String,
}

/// What a client shows of a bank.
#[derive(Serialize)]
pub struct Found {
    code: String,
    bic: String,
    name: String,
    city: String,
    /// Whether the address is known or the user has to type it.
    address: bool,
}

impl From<&Bank> for Found {
    fn from(bank: &Bank) -> Found {
        let Bank { code, bic, name, city, address } = bank.clone();
        Found { code, bic, name, city, address: !address.is_empty() }
    }
}

pub struct Banks(Vec<Bank>);

impl Banks {
    pub fn read(dir: Option<&Path>) -> Result<Banks> {
        let mut banks = parse(SHIPPED)?;
        let own = dir.map(|d| std::fs::read(d.join(OWN)));
        if let Some(Ok(own)) = own {
            for bank in parse(&import::decode(&own, MOST_DECODED)?)?.into_iter().filter(|b| !b.address.is_empty()) {
                match banks.iter_mut().find(|b| b.code == bank.code) {
                    Some(known) if known.address.is_empty() => known.address = bank.address,
                    Some(_) => {}
                    None => banks.push(bank),
                }
            }
        }
        Ok(Banks(banks))
    }

    /// Banks by code, IBAN, BIC or words of their name and city.
    pub fn find(&self, text: &str) -> Vec<&Bank> {
        let bare: String = text.split_whitespace().collect::<String>().to_uppercase();
        if bare.is_empty() {
            return vec![];
        }
        let code = if bare.starts_with("DE") && bare.len() == 22 { bare.get(4..12).unwrap_or_default() } else { &bare };
        if code.bytes().all(|b| b.is_ascii_digit()) {
            return self.0.iter().filter(|b| b.code.starts_with(code)).collect();
        }
        let by_bic: Vec<&Bank> = self.0.iter().filter(|b| matches!(bare.len(), 8 | 11) && b.bic.starts_with(&bare)).collect();
        if !by_bic.is_empty() {
            return by_bic;
        }
        let text = text.to_lowercase();
        let has_all = |b: &&Bank| {
            let words = format!("{} {}", b.name, b.city).to_lowercase();
            text.split_whitespace().all(|w| words.contains(w))
        };
        self.0.iter().filter(has_all).collect()
    }

    /// The one bank that is meant. A code nobody knows is taken as it is, since
    /// the user may know a bank the list does not.
    pub fn pick(&self, text: &str) -> Option<Bank> {
        let text = text.trim();
        match self.find(text)[..] {
            [bank] => Some(bank.clone()),
            [] if text.len() == 8 && text.bytes().all(|b| b.is_ascii_digit()) => {
                Some(Bank { code: text.to_owned(), bic: String::new(), name: text.to_owned(), city: String::new(), address: String::new() })
            }
            _ => None,
        }
    }
}

fn parse(text: &str) -> Result<Vec<Bank>> {
    let mut rows = csv::ReaderBuilder::new().delimiter(b';').flexible(true).trim(csv::Trim::All).from_reader(text.as_bytes());
    let banks: Vec<Bank> = rows.deserialize().collect::<std::result::Result<_, _>>()?;
    Ok(banks.into_iter().filter(|b| b.code.len() == 8).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bank_is_found_by_code_iban_bic_and_name() {
        let banks = Banks::read(None).unwrap();
        for text in ["10012345", "DE02 1001 2345 0000 2020 51", "TRBKDEBBXXX", "trbkdebb", "berlin trade republic"] {
            assert_eq!(banks.pick(text).map(|b| b.code).as_deref(), Some("10012345"), "{text}");
        }
        assert!(banks.find("sparkasse").len() > 100);
        assert!(banks.pick("sparkasse").is_none());
        assert!(banks.pick("").is_none());
        assert_eq!(banks.pick("99999999").unwrap().name, "99999999");
    }

    #[test]
    fn a_list_in_the_data_folder_brings_the_addresses() {
        let dir = std::env::temp_dir().join(format!("cashcalibur-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let text = "Nr.;BLZ;BIC;Institut;Ort;PIN/TAN-Zugang URL;Version\n1;12030000;BYLADEM1001;Bank;Berlin;https://fints.example.com/;FinTS V3.0\n2;99999999;;M\u{fc}nchner Bank;;https://other.example.com/;\n";
        std::fs::write(dir.join(OWN), encoding_rs::WINDOWS_1252.encode(text).0).unwrap();
        let banks = Banks::read(Some(&dir)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(banks.pick("12030000").unwrap().address, "https://fints.example.com/");
        assert_eq!(banks.pick("münchner bank 9").map(|b| b.name), None);
        assert_eq!(banks.pick("99999999").unwrap().name, "Münchner Bank");
    }
}

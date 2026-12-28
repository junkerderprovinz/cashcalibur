//! Tells from an address which chain it belongs to and whether it was copied
//! without a slip.

use bech32::segwit;
use sha2::{Digest, Sha256};
use sha3::Keccak256;

use super::keys::{Form, Key};

pub enum Wallet {
    Bitcoin,
    /// An extended key with the forms its addresses can have.
    Keys(Key, &'static [Form]),
    Litecoin,
    Ethereum,
    Solana,
}

/// Returns the wallet and its address in the one way of writing it.
pub fn read(text: &str) -> Option<(Wallet, String)> {
    // An extended key has 111, and Base58 takes far too long for much more.
    if text.len() > 120 {
        return None;
    }
    if let Some(digits) = text.strip_prefix("0x") {
        return Some((Wallet::Ethereum, ethereum(digits)?));
    }
    if let Ok((prefix, _, _)) = segwit::decode(text) {
        let wallet = match prefix.to_string().to_lowercase().as_str() {
            "bc" => Wallet::Bitcoin,
            "ltc" => Wallet::Litecoin,
            _ => return None,
        };
        return Some((wallet, text.to_lowercase()));
    }
    let wallet = match checked(text) {
        Some(bytes) => match (bytes.len(), bytes[0]) {
            (21, 0x00 | 0x05) => Wallet::Bitcoin,
            (21, 0x30 | 0x32) => Wallet::Litecoin,
            (78, _) => extended(&bytes)?,
            _ => return None,
        },
        // Solana has no checksum, only a length.
        None if bs58::decode(text).into_vec().is_ok_and(|b| b.len() == 32) => Wallet::Solana,
        None => return None,
    };
    Some((wallet, text.to_owned()))
}

/// The first bytes, seen as xpub, ypub or zpub, say what the addresses look
/// like. Some wallets hand out an xpub for all of them.
fn extended(bytes: &[u8]) -> Option<Wallet> {
    let forms: &[Form] = match bytes[..4] {
        [0x04, 0x88, 0xb2, 0x1e] => &[Form::Segwit, Form::Wrapped, Form::Legacy],
        [0x04, 0x9d, 0x7c, 0xb2] => &[Form::Wrapped],
        [0x04, 0xb2, 0x47, 0x46] => &[Form::Segwit],
        _ => return None,
    };
    Some(Wallet::Keys(Key::read(bytes)?, forms))
}

/// Base58 with four bytes of a double hash at the end.
fn checked(text: &str) -> Option<Vec<u8>> {
    let mut bytes = bs58::decode(text).into_vec().ok()?;
    let sum = bytes.split_off(bytes.len().checked_sub(4)?);
    (!bytes.is_empty() && checksum(&bytes) == sum[..]).then_some(bytes)
}

pub fn checksum(bytes: &[u8]) -> [u8; 4] {
    let twice = Sha256::digest(Sha256::digest(bytes));
    [twice[0], twice[1], twice[2], twice[3]]
}

/// The checksum lies in which letters are capitals. An address in small letters
/// goes without one.
fn ethereum(digits: &str) -> Option<String> {
    let small = digits.to_lowercase();
    if small.len() != 40 || hex::decode(&small).is_err() {
        return None;
    }
    let hash = hex::encode(Keccak256::digest(&small));
    let proper: String = small.chars().zip(hash.chars()).map(|(c, h)| if h >= '8' { c.to_ascii_uppercase() } else { c }).collect();
    (digits == small || digits == small.to_uppercase() || digits == proper).then(|| format!("0x{proper}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_far_longer_than_any_address_costs_no_time() {
        let start = std::time::Instant::now();
        assert!(read(&"z".repeat(60_000)).is_none());
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
    }

    #[test]
    fn every_kind_of_address_is_known() {
        let kind = |text| match read(text) {
            Some((Wallet::Bitcoin, _)) => "bitcoin",
            Some((Wallet::Keys(..), _)) => "keys",
            Some((Wallet::Litecoin, _)) => "litecoin",
            Some((Wallet::Ethereum, _)) => "ethereum",
            Some((Wallet::Solana, _)) => "solana",
            None => "none",
        };
        assert_eq!(kind("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"), "bitcoin");
        assert_eq!(kind("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"), "bitcoin");
        assert_eq!(kind("bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr"), "bitcoin");
        assert_eq!(kind("xpub661MyMwAqRbcFW31YEwpkMuc5THy2PSt5bDMsktWQcFF8syAmRUapSCGu8ED9W6oDMSgv6Zz8idoc4a6mr8BDzTJY47LJhkJ8UB7WEGuduB"), "keys");
        assert_eq!(kind("LdP8Qox1VAhCzLJNqrr74YovaWYyNBUWvL"), "litecoin");
        assert_eq!(kind("tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx"), "none");
        assert_eq!(kind("0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359"), "ethereum");
        assert_eq!(kind("11111111111111111111111111111111"), "solana");
    }
}

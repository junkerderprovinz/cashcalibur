//! Extended public keys, as BIP 32 describes them.

use aws_lc_rs::hmac;
use bech32::{Hrp, segwit};
use k256::elliptic_curve::sec1::ToSec1Point;
use k256::{PublicKey, SecretKey};
use ripemd::Ripemd160;
use sha2::{Digest, Sha256};

use super::reading::checksum;

/// What the addresses of a key look like.
#[derive(Clone, Copy)]
pub enum Form {
    /// Begins with 1.
    Legacy,
    /// Segwit inside of a script, begins with 3.
    Wrapped,
    /// Begins with bc1q.
    Segwit,
}

pub struct Key {
    point: PublicKey,
    chain: [u8; 32],
}

impl Key {
    /// Reads the 78 bytes an extended key consists of.
    pub fn read(bytes: &[u8]) -> Option<Key> {
        Some(Key { chain: bytes.get(13..45)?.try_into().ok()?, point: PublicKey::from_sec1_bytes(bytes.get(45..78)?).ok()? })
    }

    pub fn child(&self, index: u32) -> Option<Key> {
        let mut text = self.point.to_sec1_point(true).as_bytes().to_vec();
        text.extend(index.to_be_bytes());
        let mac = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA512, &self.chain), &text);
        let (step, chain) = mac.as_ref().split_at(32);
        let point = self.point.to_projective() + SecretKey::from_slice(step).ok()?.public_key().to_projective();
        Some(Key { point: PublicKey::from_affine(point.to_affine()).ok()?, chain: chain.try_into().ok()? })
    }

    pub fn address(&self, form: Form) -> String {
        let hash = short_hash(self.point.to_sec1_point(true).as_bytes());
        match form {
            Form::Legacy => with_checksum(0x00, &hash),
            Form::Wrapped => with_checksum(0x05, &short_hash(&[&[0x00, 0x14], &hash[..]].concat())),
            Form::Segwit => segwit::encode_v0(Hrp::parse_unchecked("bc"), &hash).unwrap_or_default(),
        }
    }
}

fn short_hash(bytes: &[u8]) -> [u8; 20] {
    Ripemd160::digest(Sha256::digest(bytes)).into()
}

fn with_checksum(version: u8, hash: &[u8]) -> String {
    let mut bytes = [&[version], hash].concat();
    bytes.extend(checksum(&bytes));
    bs58::encode(bytes).into_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Key {
        Key::read(&bs58::decode(text).into_vec().unwrap()[..78]).unwrap()
    }

    /// Test vector 2 of BIP 32.
    #[test]
    fn a_child_is_the_documented_one() {
        let root = key("xpub661MyMwAqRbcFW31YEwpkMuc5THy2PSt5bDMsktWQcFF8syAmRUapSCGu8ED9W6oDMSgv6Zz8idoc4a6mr8BDzTJY47LJhkJ8UB7WEGuduB");
        let first = key("xpub69H7F5d8KSRgmmdJg2KhpAK8SR3DjMwAdkxj3ZuxV27CprR9LgpeyGmXUbC6wb7ERfvrnKZjXoUmmDznezpbZb7ap6r1D3tgFxHmwMkQTPH");
        let child = root.child(0).unwrap();
        assert_eq!((child.point, child.chain), (first.point, first.chain));
    }

    /// The addresses of the private key 1, which BIP 173 uses as well.
    #[test]
    fn addresses_have_the_form_that_was_asked_for() {
        let of = |hex: &str| Key { point: PublicKey::from_sec1_bytes(&hex::decode(hex).unwrap()).unwrap(), chain: [0; 32] };
        let first = of("0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
        assert_eq!(first.address(Form::Legacy), "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH");
        assert_eq!(first.address(Form::Segwit), "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
        assert_eq!(first.address(Form::Wrapped), "3JvL6Ymt8MVWiCNHC7oWU6nLeHNJKLZGLN");
    }
}

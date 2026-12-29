//! Encrypts a message for one browser (RFC 8291) and signs it as this server
//! (RFC 8292).

use anyhow::anyhow;
use aws_lc_rs::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{ECDH_P256, PrivateKey, UnparsedPublicKey, agree};
use aws_lc_rs::error::Unspecified;
use aws_lc_rs::hkdf::{HKDF_SHA256, KeyType, Prk, Salt};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use jiff::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::secrets::random;

const RECORD: u32 = 4096;
/// Tells a push service whom to ask when something goes wrong.
const CONTACT: &str = "https://github.com/junkerderprovinz/cashcalibur";

/// What browsers know this server by.
#[derive(Serialize, Deserialize)]
pub struct Identity(Vec<u8>);

impl Identity {
    pub fn new() -> anyhow::Result<Identity> {
        let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())?;
        Ok(Identity(key.as_ref().to_vec()))
    }

    fn key(&self) -> anyhow::Result<EcdsaKeyPair> {
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &self.0).map_err(|e| anyhow!("read the push key: {e}"))
    }

    pub fn public(&self) -> anyhow::Result<String> {
        Ok(BASE64.encode(self.key()?.public_key()))
    }

    /// The `Authorization` for a push service, by its scheme and host.
    pub fn sign(&self, service: &str, now: Timestamp) -> anyhow::Result<String> {
        let claims = json!({ "aud": service, "exp": (now + 12.hours()).as_second(), "sub": CONTACT });
        let text = format!("{}.{}", BASE64.encode(r#"{"typ":"JWT","alg":"ES256"}"#), BASE64.encode(claims.to_string()));
        let signature = self.key()?.sign(&SystemRandom::new(), text.as_bytes())?;
        Ok(format!("vapid t={text}.{}, k={}", BASE64.encode(signature), self.public()?))
    }
}

pub fn encrypt(message: &[u8], browser: &[u8], auth: &[u8]) -> anyhow::Result<Vec<u8>> {
    Ok(encrypt_with(message, browser, auth, &PrivateKey::generate(&ECDH_P256)?, random()?)?)
}

fn encrypt_with(message: &[u8], browser: &[u8], auth: &[u8], own: &PrivateKey, salt: [u8; 16]) -> Result<Vec<u8>, Unspecified> {
    let public = own.compute_public_key()?;
    let public = public.as_ref();
    let info = [b"WebPush: info\0", browser, public].concat();
    let shared: [u8; 32] =
        agree(own, UnparsedPublicKey::new(&ECDH_P256, browser), Unspecified, |secret| expand(&Salt::new(HKDF_SHA256, auth).extract(secret), &info))?;
    let keys = Salt::new(HKDF_SHA256, &salt).extract(&shared);
    let key: [u8; 16] = expand(&keys, b"Content-Encoding: aes128gcm\0")?;
    let nonce: [u8; 12] = expand(&keys, b"Content-Encoding: nonce\0")?;
    // The two marks the end of the last record.
    let mut sealed = [message, &[2]].concat();
    LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &key)?).seal_in_place_append_tag(Nonce::from(&nonce), Aad::empty(), &mut sealed)?;
    Ok([&salt[..], &RECORD.to_be_bytes(), &[public.len() as u8], public, &sealed].concat())
}

struct Length(usize);

impl KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

fn expand<const N: usize>(from: &Prk, info: &[u8]) -> Result<[u8; N], Unspecified> {
    let mut out = [0; N];
    from.expand(&[info], Length(N))?.fill(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey as Verifier};

    use super::*;

    /// The example of RFC 8291, section 5 and appendix A.
    #[test]
    fn encrypts_like_the_example_of_the_standard() {
        let bytes = |text: &str| BASE64.decode(text).unwrap();
        let own = PrivateKey::from_private_key(&ECDH_P256, &bytes("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")).unwrap();
        let browser = bytes("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4");
        let salt = bytes("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let sealed = encrypt_with(b"When I grow up, I want to be a watermelon", &browser, &bytes("BTBZMqHH6r4Tts7J_aSIgg"), &own, salt).unwrap();
        let head = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8";
        let text = "8pfeW0KbunFT06SuDKoJH9Ql87S1QUrdirN6GcG7sFz1y1sqLgVi1VhjVkHsUoEsbI_0LpXMuGvnzQ";
        assert_eq!(sealed, [bytes(head), bytes(text)].concat());
    }

    #[test]
    fn signs_for_one_service_and_a_short_time() {
        let identity = Identity::new().unwrap();
        let header = identity.sign("https://push.example.org", Timestamp::from_second(1_800_000_000).unwrap()).unwrap();
        let (token, key) = header.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
        assert_eq!(key, identity.public().unwrap());
        let (text, signature) = token.rsplit_once('.').unwrap();
        let public = Verifier::new(&ECDSA_P256_SHA256_FIXED, BASE64.decode(key).unwrap());
        public.verify(text.as_bytes(), &BASE64.decode(signature).unwrap()).unwrap();
        let claims: serde_json::Value = serde_json::from_slice(&BASE64.decode(text.split_once('.').unwrap().1).unwrap()).unwrap();
        assert_eq!((&claims["aud"], &claims["exp"]), (&json!("https://push.example.org"), &json!(1_800_043_200)));
    }
}

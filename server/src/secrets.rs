//! Seals what must not be read by others, such as the tokens of outside services.

use anyhow::Context;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::Result;

const NONCE: usize = 24;

/// How a password becomes a key.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Stretch {
    salt: [u8; 16],
    memory: u32,
    passes: u32,
    lanes: u32,
}

impl Stretch {
    pub fn new() -> anyhow::Result<Stretch> {
        Ok(Stretch { salt: random()?, memory: 64 << 10, passes: 3, lanes: 4 })
    }

    /// None if the numbers, which come from a file, make no sense or ask for
    /// more than there is.
    pub fn key(&self, password: &str) -> Option<[u8; 32]> {
        if self.memory > 256 << 10 || self.passes > 10 || self.lanes > 16 {
            return None;
        }
        let params = Params::new(self.memory, self.passes, self.lanes, Some(32)).ok()?;
        let mut key = [0; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into(password.as_bytes(), &self.salt, &mut key).ok()?;
        Some(key)
    }
}

pub struct Vault {
    pub key: [u8; 32],
    cipher: XChaCha20Poly1305,
    /// Opens what is still sealed with the key before this one.
    older: Option<XChaCha20Poly1305>,
}

impl Vault {
    pub fn with(key: [u8; 32]) -> Vault {
        Vault { key, cipher: XChaCha20Poly1305::new(&key.into()), older: None }
    }

    /// Opens what this older key has sealed as well.
    pub fn or(self, older: Option<[u8; 32]>) -> Vault {
        Vault { older: older.map(|key| XChaCha20Poly1305::new(&key.into())), ..self }
    }

    pub fn seal<T: Serialize>(&self, value: &T) -> anyhow::Result<Vec<u8>> {
        self.seal_bytes(&serde_json::to_vec(value)?, b"")
    }

    pub fn unseal<T: DeserializeOwned>(&self, sealed: &[u8]) -> anyhow::Result<T> {
        Ok(serde_json::from_slice(&self.unseal_bytes(sealed, b"")?)?)
    }

    /// What is sealed as one thing does not open as another.
    pub fn seal_bytes(&self, plain: &[u8], what: &[u8]) -> anyhow::Result<Vec<u8>> {
        let nonce = random::<NONCE>()?;
        let sealed = self.cipher.encrypt(&XNonce::from(nonce), Payload { msg: plain, aad: what }).map_err(|_| anyhow::anyhow!("encrypt"))?;
        Ok([&nonce[..], &sealed].concat())
    }

    pub fn unseal_bytes(&self, sealed: &[u8], what: &[u8]) -> anyhow::Result<Vec<u8>> {
        let (nonce, sealed) = sealed.split_first_chunk::<NONCE>().context("too short to be encrypted")?;
        let open = |cipher: &XChaCha20Poly1305| cipher.decrypt(&XNonce::from(*nonce), Payload { msg: sealed, aad: what }).ok();
        open(&self.cipher).or_else(|| open(self.older.as_ref()?)).context("sealed with another key")
    }

    pub fn read<T: DeserializeOwned>(&self, db: &Connection, key: &str) -> Result<Option<T>> {
        let sealed: Option<Vec<u8>> = db.query_row("SELECT value FROM secret WHERE key = ?", [key], |r| r.get(0)).optional()?;
        Ok(sealed.map(|s| self.unseal(&s)).transpose()?)
    }

    pub fn write<T: Serialize>(&self, db: &Connection, key: &str, value: &T) -> Result {
        db.execute("INSERT OR REPLACE INTO secret (key, value) VALUES (?, ?)", params![key, self.seal(value)?])?;
        Ok(())
    }
}

pub fn forget(db: &Connection, key: &str) -> Result {
    db.execute("DELETE FROM secret WHERE key = ?", [key])?;
    Ok(())
}

pub fn random<const N: usize>() -> anyhow::Result<[u8; N]> {
    let mut raw = [0u8; N];
    getrandom::fill(&mut raw).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
    Ok(raw)
}

/// Seals the secrets, the bank access and the second factors in a database with
/// another key.
pub fn reseal(db: &Connection, from: &Vault, to: &Vault) -> anyhow::Result<()> {
    for (read, write) in [
        ("SELECT key, value FROM secret", "UPDATE secret SET value = ?2 WHERE key = ?1"),
        ("SELECT id, access FROM bank WHERE access IS NOT NULL", "UPDATE bank SET access = ?2 WHERE id = ?1"),
        ("SELECT person_id, secret FROM second_factor", "UPDATE second_factor SET secret = ?2 WHERE person_id = ?1"),
        ("SELECT rowid, outcome FROM press", "UPDATE press SET outcome = ?2 WHERE rowid = ?1"),
        ("SELECT rowid, code FROM consent WHERE code IS NOT NULL", "UPDATE consent SET code = ?2 WHERE rowid = ?1"),
    ] {
        let mut read = db.prepare(read)?;
        let sealed = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(Value, Vec<u8>)>>>()?;
        for (key, sealed) in sealed {
            db.execute(write, params![key, to.seal(&from.unseal::<serde_json::Value>(&sealed)?)?])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_key_opens_it_again() {
        let sealed = Vault::with([1; 32]).seal(&"token").unwrap();
        assert!(!sealed.windows(5).any(|w| w == b"token"));
        assert_eq!(Vault::with([1; 32]).unseal::<String>(&sealed).unwrap(), "token");
        assert!(Vault::with([2; 32]).unseal::<String>(&sealed).is_err());
        assert!(Vault::with([1; 32]).unseal_bytes(&sealed, b"a receipt").is_err());
    }
}

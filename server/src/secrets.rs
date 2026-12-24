//! Keeps the keys and tokens of outside services unreadable in the database.

use std::path::Path;

use anyhow::{Context, bail};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Result;

const NONCE: usize = 24;

pub struct Vault(XChaCha20Poly1305);

impl Vault {
    /// Reads the key file or writes a new one on the first start.
    pub fn open(path: &Path) -> anyhow::Result<Vault> {
        let key = match std::fs::read(path) {
            Ok(key) => key,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let key = random::<32>()?.to_vec();
                write_private(path, &key).with_context(|| format!("write {}", path.display()))?;
                key
            }
            Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
        };
        let Ok(key) = <[u8; 32]>::try_from(key) else { bail!("{} is not a key", path.display()) };
        Ok(Vault::with(key))
    }

    pub fn with(key: [u8; 32]) -> Vault {
        Vault(XChaCha20Poly1305::new(&key.into()))
    }

    pub fn seal<T: Serialize>(&self, value: &T) -> anyhow::Result<Vec<u8>> {
        let nonce = random::<NONCE>()?;
        let sealed = self.0.encrypt(&XNonce::from(nonce), serde_json::to_vec(value)?.as_slice()).map_err(|_| anyhow::anyhow!("encrypt"))?;
        Ok([&nonce[..], &sealed].concat())
    }

    pub fn unseal<T: DeserializeOwned>(&self, sealed: &[u8]) -> anyhow::Result<T> {
        let (nonce, sealed) = sealed.split_first_chunk::<NONCE>().context("too short to be encrypted")?;
        let plain = self.0.decrypt(&XNonce::from(*nonce), sealed).map_err(|_| anyhow::anyhow!("the key file does not fit the database"))?;
        Ok(serde_json::from_slice(&plain)?)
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

/// Opens what another server has sealed and seals it for this one.
pub fn reseal(from: &Vault, to: &Vault, sealed: &[u8]) -> anyhow::Result<Vec<u8>> {
    to.seal(&from.unseal::<serde_json::Value>(sealed)?)
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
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
    }
}

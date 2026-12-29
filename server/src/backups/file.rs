//! What a backup looks like as a file: a line that names it, a readable head
//! and a compressed archive, which a password seals piece by piece.

use std::io::{self, Read, Write};

use aead_stream::{DecryptorBE32, EncryptorBE32};
use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::Payload;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::db;
use crate::error::{Error, Result};
use crate::secrets::{Stretch, random};

/// Every backup starts with these bytes, so they stay as they are whatever the app is called.
const MAGIC: &[u8] = b"CoinRealm backup\n";
/// What the database is called in a backup, which has to stay the same for the same reason.
pub const DATABASE: &str = "coinrealm.db";
const FORMAT: u32 = 1;
const PIECE: usize = 64 << 10;
const SEALED: usize = PIECE + 16;
const LONGEST_HEAD: usize = 4096;

pub const BROKEN: Error = Error::Invalid("backup_broken");

#[derive(Serialize, Deserialize)]
pub struct Head {
    format: u32,
    schema: i64,
    app: String,
    pub made: Timestamp,
    /// Whether keys and bank access are in it.
    pub access: bool,
    pub lock: Option<Lock>,
}

#[derive(Serialize, Deserialize)]
pub struct Lock {
    #[serde(flatten)]
    stretch: Stretch,
    nonce: [u8; 19],
}

/// Opens and seals backups in place of the password it was made from.
#[derive(Clone, Serialize, Deserialize)]
pub struct Key {
    stretch: Stretch,
    key: [u8; 32],
}

impl Head {
    pub fn new(made: Timestamp, access: bool) -> Head {
        Head { format: FORMAT, schema: db::newest(), app: env!("CARGO_PKG_VERSION").into(), made, access, lock: None }
    }
}

impl Key {
    pub fn new(password: &str) -> Result<Key> {
        Key::stretch(password, Stretch::new()?)
    }

    pub fn of(password: &str, lock: &Lock) -> Result<Key> {
        Key::stretch(password, lock.stretch.clone())
    }

    pub fn fits(&self, lock: &Lock) -> bool {
        self.stretch == lock.stretch
    }

    fn stretch(password: &str, stretch: Stretch) -> Result<Key> {
        let key = stretch.key(password).ok_or(BROKEN)?;
        Ok(Key { stretch, key })
    }
}

/// Takes the archive and writes it behind the head.
pub struct Writer<W> {
    out: W,
    seal: Option<(EncryptorBE32<XChaCha20Poly1305>, Vec<u8>)>,
    piece: Vec<u8>,
}

impl<W: Write> Writer<W> {
    pub fn new(mut out: W, head: Head, key: Option<&Key>) -> Result<Writer<W>> {
        let lock = match key {
            Some(key) => Some(Lock { stretch: key.stretch.clone(), nonce: random()? }),
            None => None,
        };
        let head = Head { lock, ..head };
        let text = serde_json::to_vec(&head)?;
        let start = [MAGIC, &(text.len() as u32).to_be_bytes(), &text].concat();
        out.write_all(&start)?;
        let seal = key.zip(head.lock).map(|(key, lock)| (EncryptorBE32::new(&key.key.into(), &lock.nonce.into()), start));
        Ok(Writer { out, seal, piece: Vec::with_capacity(PIECE) })
    }

    pub fn finish(mut self) -> io::Result<W> {
        if let Some((seal, head)) = self.seal {
            let last = seal.encrypt_last(Payload { msg: &self.piece, aad: &head }).map_err(io::Error::other)?;
            self.out.write_all(&last)?;
        }
        Ok(self.out)
    }
}

impl<W: Write> Write for Writer<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let Some((seal, head)) = &mut self.seal else { return self.out.write(bytes) };
        // A full piece waits, since the last one is sealed differently.
        if self.piece.len() == PIECE {
            self.out.write_all(&seal.encrypt_next(Payload { msg: &self.piece, aad: head }).map_err(io::Error::other)?)?;
            self.piece.clear();
        }
        let part = &bytes[..bytes.len().min(PIECE - self.piece.len())];
        self.piece.extend_from_slice(part);
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Copies a backup that anybody can read and seals it on the way.
pub fn seal(mut from: impl Read, to: impl Write, key: &Key) -> Result {
    let (head, _) = head(&mut from)?;
    pack(head, from, to, key)
}

/// Seals the archive of a backup behind its head.
pub fn pack(head: Head, mut archive: impl Read, to: impl Write, key: &Key) -> Result {
    let mut sealed = Writer::new(to, head, Some(key))?;
    io::copy(&mut archive, &mut sealed)?;
    Ok(sealed.finish()?.flush()?)
}

/// Reads the head and refuses what this version does not understand. The
/// second part is the head as it was written.
pub fn head(file: &mut impl Read) -> Result<(Head, Vec<u8>)> {
    let mut start = [0; MAGIC.len()];
    if file.read_exact(&mut start).is_err() || start != MAGIC {
        return Err(Error::Invalid("backup_unknown"));
    }
    let mut length = [0; 4];
    file.read_exact(&mut length).map_err(|_| BROKEN)?;
    let count = u32::from_be_bytes(length) as usize;
    if count > LONGEST_HEAD {
        return Err(BROKEN);
    }
    let mut text = vec![0; count];
    file.read_exact(&mut text).map_err(|_| BROKEN)?;

    #[derive(Deserialize)]
    struct Age {
        format: u32,
        schema: i64,
    }
    let age: Age = serde_json::from_slice(&text).map_err(|_| BROKEN)?;
    if age.format > FORMAT || age.schema > db::newest() {
        return Err(Error::Invalid("backup_newer"));
    }
    Ok((serde_json::from_slice(&text).map_err(|_| BROKEN)?, [MAGIC, &length, &text].concat()))
}

/// The archive behind the head. A key that does not open the first piece comes
/// from another password.
pub fn body(mut file: impl Read + 'static, lock: Option<(&Lock, &Key)>, head: Vec<u8>) -> Result<Box<dyn Read>> {
    let Some((lock, key)) = lock else { return Ok(Box::new(file)) };
    let next = piece(&mut file)?;
    let mut reader = Reader { file, open: Some(DecryptorBE32::new(&key.key.into(), &lock.nonce.into())), head, plain: io::Cursor::default(), next };
    reader.advance().map_err(|_| Error::Invalid("wrong_password"))?;
    Ok(Box::new(reader))
}

struct Reader<R> {
    file: R,
    /// Gone after the last piece.
    open: Option<DecryptorBE32<XChaCha20Poly1305>>,
    head: Vec<u8>,
    plain: io::Cursor<Vec<u8>>,
    /// Read ahead, to know which piece is the last.
    next: Vec<u8>,
}

impl<R: Read> Reader<R> {
    fn advance(&mut self) -> io::Result<()> {
        let Some(mut open) = self.open.take() else { return Ok(()) };
        let sealed = std::mem::replace(&mut self.next, piece(&mut self.file)?);
        let payload = Payload { msg: &sealed, aad: &self.head };
        let plain = if self.next.is_empty() {
            open.decrypt_last(payload)
        } else {
            let plain = open.decrypt_next(payload);
            self.open = Some(open);
            plain
        };
        self.plain = io::Cursor::new(plain.map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?);
        Ok(())
    }
}

impl<R: Read> Read for Reader<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        loop {
            let count = self.plain.read(into)?;
            if count > 0 || self.open.is_none() {
                return Ok(count);
            }
            self.advance()?;
        }
    }
}

fn piece(file: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(SEALED);
    file.take(SEALED as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

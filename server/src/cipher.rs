//! The cryptography of SQLCipher on top of AWS-LC, which is here for HTTPS
//! anyway. The files are those of SQLCipher 4, so its own tools open them too.

use std::ffi::{c_char, c_int, c_uchar, c_void};
use std::num::NonZeroU32;
use std::ptr::null_mut;
use std::slice::{from_raw_parts, from_raw_parts_mut};

use aws_lc_rs::cipher::{AES_256, DecryptingKey, DecryptionContext, EncryptingKey, EncryptionContext, UnboundCipherKey};
use aws_lc_rs::error::Unspecified;
use aws_lc_rs::hmac::{self, HMAC_SHA512};
use aws_lc_rs::iv::FixedLength;
use aws_lc_rs::{pbkdf2, rand};
use rusqlite::ffi::{SQLITE_ERROR, SQLITE_OK};

const KEY: usize = 32;
const BLOCK: usize = 16;
const MAC: usize = 64;
/// SQLCipher's number for SHA-512, the only hash its version 4 uses.
const SHA512: c_int = 2;
const ENCRYPT: c_int = 1;

type Ctx = *mut c_void;
type Bytes = *const c_uchar;

/// `sqlcipher_provider` in the source of SQLCipher.
#[repr(C)]
pub struct Provider {
    init: Option<extern "C" fn() -> c_int>,
    shutdown: Option<extern "C" fn()>,
    name: extern "C" fn(Ctx) -> *const c_char,
    add_random: extern "C" fn(Ctx, *const c_void, c_int) -> c_int,
    random: unsafe extern "C" fn(Ctx, *mut c_uchar, c_int) -> c_int,
    hmac: unsafe extern "C" fn(Ctx, c_int, Bytes, c_int, Bytes, c_int, Bytes, c_int, *mut c_uchar) -> c_int,
    kdf: unsafe extern "C" fn(Ctx, c_int, Bytes, c_int, Bytes, c_int, c_int, c_int, *mut c_uchar) -> c_int,
    cipher: unsafe extern "C" fn(Ctx, c_int, Bytes, c_int, Bytes, Bytes, c_int, *mut c_uchar) -> c_int,
    cipher_name: extern "C" fn(Ctx) -> *const c_char,
    key_size: extern "C" fn(Ctx) -> c_int,
    iv_size: extern "C" fn(Ctx) -> c_int,
    block_size: extern "C" fn(Ctx) -> c_int,
    hmac_size: extern "C" fn(Ctx, c_int) -> c_int,
    ctx_init: extern "C" fn(*mut Ctx) -> c_int,
    ctx_free: extern "C" fn(*mut Ctx) -> c_int,
    fips_status: extern "C" fn(Ctx) -> c_int,
    version: extern "C" fn(Ctx) -> *const c_char,
    next: *mut Provider,
}

/// SQLCipher calls this once, by the name `.cargo/config.toml` gives it.
///
/// # Safety
/// `provider` points to room for one provider.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cashcalibur_cipher(provider: *mut Provider) -> c_int {
    let ours = Provider {
        init: None,
        shutdown: None,
        name,
        add_random,
        random,
        hmac,
        kdf,
        cipher,
        cipher_name,
        key_size,
        iv_size: block_size,
        block_size,
        hmac_size,
        ctx_init: ctx,
        ctx_free: ctx,
        fips_status,
        version,
        next: null_mut(),
    };
    unsafe { provider.write(ours) };
    SQLITE_OK
}

extern "C" fn name(_: Ctx) -> *const c_char {
    c"aws-lc".as_ptr()
}

extern "C" fn version(_: Ctx) -> *const c_char {
    c"aws-lc-rs".as_ptr()
}

extern "C" fn cipher_name(_: Ctx) -> *const c_char {
    c"AES-256-CBC".as_ptr()
}

extern "C" fn key_size(_: Ctx) -> c_int {
    KEY as c_int
}

extern "C" fn block_size(_: Ctx) -> c_int {
    BLOCK as c_int
}

extern "C" fn hmac_size(_: Ctx, hash: c_int) -> c_int {
    if hash == SHA512 { MAC as c_int } else { 0 }
}

extern "C" fn ctx(_: *mut Ctx) -> c_int {
    SQLITE_OK
}

extern "C" fn fips_status(_: Ctx) -> c_int {
    0
}

/// AWS-LC takes its randomness from the system.
extern "C" fn add_random(_: Ctx, _: *const c_void, _: c_int) -> c_int {
    SQLITE_OK
}

unsafe extern "C" fn random(_: Ctx, out: *mut c_uchar, length: c_int) -> c_int {
    answer(rand::fill(unsafe { from_raw_parts_mut(out, length as usize) }))
}

unsafe extern "C" fn hmac(
    _: Ctx,
    hash: c_int,
    key: Bytes,
    key_length: c_int,
    a: Bytes,
    a_length: c_int,
    b: Bytes,
    b_length: c_int,
    out: *mut c_uchar,
) -> c_int {
    if hash != SHA512 || a.is_null() {
        return SQLITE_ERROR;
    }
    let mut mac = hmac::Context::with_key(&hmac::Key::new(HMAC_SHA512, unsafe { from_raw_parts(key, key_length as usize) }));
    mac.update(unsafe { from_raw_parts(a, a_length as usize) });
    if !b.is_null() {
        mac.update(unsafe { from_raw_parts(b, b_length as usize) });
    }
    unsafe { from_raw_parts_mut(out, MAC) }.copy_from_slice(mac.sign().as_ref());
    SQLITE_OK
}

unsafe extern "C" fn kdf(
    _: Ctx,
    hash: c_int,
    secret: Bytes,
    secret_length: c_int,
    salt: Bytes,
    salt_length: c_int,
    rounds: c_int,
    key_length: c_int,
    out: *mut c_uchar,
) -> c_int {
    let Some(rounds) = NonZeroU32::new(rounds as u32).filter(|_| hash == SHA512) else { return SQLITE_ERROR };
    let (secret, salt) = unsafe { (from_raw_parts(secret, secret_length as usize), from_raw_parts(salt, salt_length as usize)) };
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA512, rounds, salt, secret, unsafe { from_raw_parts_mut(out, key_length as usize) });
    SQLITE_OK
}

unsafe extern "C" fn cipher(_: Ctx, mode: c_int, key: Bytes, key_length: c_int, iv: Bytes, from: Bytes, length: c_int, out: *mut c_uchar) -> c_int {
    let (key, iv) = unsafe { (from_raw_parts(key, key_length as usize), iv.cast::<[u8; BLOCK]>().read()) };
    // Both may be the same page.
    unsafe { from.copy_to(out, length as usize) };
    let page = unsafe { from_raw_parts_mut(out, length as usize) };
    answer(if mode == ENCRYPT { encrypt(key, iv, page) } else { decrypt(key, iv, page) })
}

fn encrypt(key: &[u8], iv: [u8; BLOCK], page: &mut [u8]) -> Result<(), Unspecified> {
    let key = EncryptingKey::cbc(UnboundCipherKey::new(&AES_256, key)?)?;
    key.less_safe_encrypt(page, EncryptionContext::Iv128(FixedLength::from(iv))).map(|_| ())
}

fn decrypt(key: &[u8], iv: [u8; BLOCK], page: &mut [u8]) -> Result<(), Unspecified> {
    let key = DecryptingKey::cbc(UnboundCipherKey::new(&AES_256, key)?)?;
    key.decrypt(page, DecryptionContext::Iv128(FixedLength::from(iv))).map(|_| ())
}

fn answer(done: Result<(), Unspecified>) -> c_int {
    if done.is_ok() { SQLITE_OK } else { SQLITE_ERROR }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    use tempfile::TempDir;

    #[test]
    fn a_keyed_database_opens_with_its_key_alone() {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("a.db");
        let open = |key: &str| {
            let db = Connection::open(&path).unwrap();
            db.pragma_update(None, "key", format!("x'{}'", key.repeat(32))).unwrap();
            db
        };
        open("07").execute_batch("CREATE TABLE a (b TEXT); INSERT INTO a VALUES ('Kamera')").unwrap();
        let read = |db: Connection| db.query_row("SELECT b FROM a", [], |r| r.get::<_, String>(0));
        assert_eq!(read(open("07")).unwrap(), "Kamera");
        assert!(read(open("08")).is_err());
        assert!(read(Connection::open(&path).unwrap()).is_err());
        assert!(!std::fs::read(&path).unwrap().windows(6).any(|w| w == b"Kamera"));
    }
}

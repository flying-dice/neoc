//! `@lute/crypto`, as Lute's `lute/crypto/src/crypto.cpp` builds it (`luteopen_crypto`): a read-only table with
//! `digest`, the `hash` algorithms it takes, `secretbox` and `password`.
//!
//! The algorithms are Lute's, byte for byte, so data crosses between Lute and neoc:
//! - `digest` is `BoringSSL`'s `EVP_Digest` over `md5`, `sha1`, `sha256`, `sha512` and `blake2b256`, and answers a
//!   `buffer`; the message is a string or a buffer. A hash is an opaque light userdata, as in Lute;
//! - `secretbox` is libsodium's `crypto_secretbox_easy`, XSalsa20-Poly1305: a 32-byte key, a random 24-byte nonce,
//!   and a ciphertext of the 16-byte tag followed by the encrypted message. `seal` answers a frozen table of three
//!   buffers; `open` raises when the message does not verify;
//! - `password` is libsodium's `crypto_pwhash_str` at the `SENSITIVE` limits: Argon2id (version 0x13), 4 passes, 1 GiB,
//!   one lane, a 16-byte salt and a 32-byte hash, as the string `$argon2id$v=19$m=1048576,t=4,p=1$<salt>$<hash>`
//!   (unpadded base64) held in a 128-byte buffer, NUL-padded. `verify` accepts any Argon2 string libsodium would.
//!
//! Errors are raised as Lute's are, as plain strings ([`neoc_vm_core::lute::function`]): `luaL_error`'s after the
//! calling line, a wrong argument as `luaL_typeerrorL` words it. Where Lute's C++ has a slip, neoc keeps the message
//! (`seal` with a mis-sized key says `open: key buffer should be 32 bytes`).
//!
//! A message or a password may also be a number, taken as its string form (`digest(md5, 1)` is the digest of `"1"`), as
//! Lute's `lua_isstring` and `luaL_checklstring` take one.
//!
//! Known differences: a ciphertext shorter than the 16-byte tag, which makes Lute's C++ compute a
//! negative length, fails to verify. Lute reports a failed `crypto_pwhash_str` as "hit memory limit for password
//! hashing"; neoc says the same for any failure.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use argon2::password_hash::{Output, ParamsString, PasswordHash, SaltString};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use blake2::Blake2b;
use blake2::digest::consts::U32;
use crypto_secretbox::aead::{Aead as _, KeyInit as _};
use crypto_secretbox::{Key, Nonce, XSalsa20Poly1305};
use md5::{Digest as _, Md5};
use neoc_vm_core::lute::{LuteError, LuteResult, function};
use neoc_vm_core::mlua::{self, Buffer, LightUserData, Lua, MultiValue, Table, Value};
use sha1::Sha1;
use sha2::{Sha256, Sha512};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "crypto", open }
}

/// `crypto_secretbox_KEYBYTES`, `crypto_secretbox_NONCEBYTES` and `crypto_secretbox_MACBYTES`.
const KEY_BYTES: usize = 32;
const NONCE_BYTES: usize = 24;
const MAC_BYTES: usize = 16;
/// `crypto_pwhash_STRBYTES`: the buffer a password hash is held in.
const PWHASH_STRBYTES: usize = 128;
/// `crypto_pwhash_OPSLIMIT_SENSITIVE` and `crypto_pwhash_MEMLIMIT_SENSITIVE` (in KiB), as Argon2id passes and memory.
const PWHASH_PASSES: u32 = 4;
#[cfg(not(test))]
const PWHASH_MEMORY_KIB: u32 = 1_048_576;
/// Unit tests hash with 8 MiB (libsodium's `MEMLIMIT_MIN` is 8 KiB), so `hash` runs in milliseconds; the hash carries
/// its parameters, so `verify` reads it as it reads Lute's. The 1 GiB hash is the `@slow` scenario of feature 030.
#[cfg(test)]
const PWHASH_MEMORY_KIB: u32 = 8192;
const PWHASH_SALT_BYTES: usize = 16;
const PWHASH_OUTPUT_BYTES: usize = 32;

/// The algorithms of `crypto.hash`, by the name Lute gives each.
const HASHES: [&str; 5] = ["md5", "sha1", "sha256", "sha512", "blake2b256"];

/// One byte per algorithm: the address of each is what that algorithm's handle holds, as Lute's holds `EVP_md5()`.
static HASH_IDS: [u8; 5] = [0, 1, 2, 3, 4];

fn address(index: usize) -> *mut std::ffi::c_void {
    std::ptr::from_ref(&HASH_IDS[index]).cast_mut().cast()
}

fn handle(index: usize) -> Value {
    Value::LightUserData(LightUserData(address(index)))
}

/// The algorithm a handle names, if it is one of [`HASH_IDS`].
fn algorithm(value: &Value) -> Option<usize> {
    let Value::LightUserData(LightUserData(pointer)) = value else { return None };
    (0..HASHES.len()).find(|index| address(*index) == *pointer)
}

/// The type Luau names a value by: mlua tells integers from other numbers, Luau calls both `number`.
fn luau_type(value: &Value) -> &'static str {
    match value {
        Value::Integer(_) | Value::Number(_) => "number",
        other => other.type_name(),
    }
}

/// `luaL_typeerrorL`: `invalid argument #<n> to '<function>' (<expected> expected, got <type>)`.
fn type_error(index: usize, function: &str, expected: &str, got: &Value) -> LuteError {
    let got = if got.is_nil() { "no value" } else { luau_type(got) };
    LuteError::Located(format!("invalid argument #{index} to '{function}' ({expected} expected, got {got})"))
}

fn count_error(function: &str, expected: &str, got: usize) -> LuteError {
    LuteError::Located(format!("{function}: expected {expected}, but got {got}"))
}

/// The bytes of a string, or of a number's string form (`lua_tolstring`), as `lua_isstring` takes both; `None` for
/// any other value.
fn text(lua: &Lua, value: &Value) -> LuteResult<Option<Vec<u8>>> {
    match value {
        Value::String(string) => Ok(Some(string.as_bytes().to_vec())),
        Value::Integer(_) | Value::Number(_) => {
            Ok(lua.coerce_string(value.clone())?.map(|string| string.as_bytes().to_vec()))
        }
        _ => Ok(None),
    }
}

/// `extractData`: the bytes of a string (or a number's string form) or a buffer.
fn data(lua: &Lua, value: &Value, index: usize, function: &str) -> LuteResult<Vec<u8>> {
    if let Value::Buffer(buffer) = value {
        return Ok(buffer.to_vec());
    }
    text(lua, value)?.ok_or_else(|| type_error(index, function, "string or buffer", value))
}

/// `luaL_checklstring`: the bytes of a string, or of a number's string form.
fn string_arg(lua: &Lua, value: &Value, index: usize, function: &str) -> LuteResult<Vec<u8>> {
    text(lua, value)?.ok_or_else(|| type_error(index, function, "string", value))
}

/// `luaL_checkbuffer`.
fn buffer_arg(value: &Value, index: usize, function: &str) -> LuteResult<Buffer> {
    match value {
        Value::Buffer(buffer) => Ok(buffer.clone()),
        other => Err(type_error(index, function, "buffer", other)),
    }
}

/// The digest of `message` by the algorithm numbered `index` of [`HASHES`].
fn digest_of(index: usize, message: &[u8]) -> Vec<u8> {
    match index {
        0 => Md5::digest(message).to_vec(),
        1 => Sha1::digest(message).to_vec(),
        2 => Sha256::digest(message).to_vec(),
        3 => Sha512::digest(message).to_vec(),
        _ => Blake2b::<U32>::digest(message).to_vec(),
    }
}

fn random<const N: usize>() -> LuteResult<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|e| LuteError::Located(format!("no randomness: {e}")))?;
    Ok(bytes)
}

/// `crypto_secretbox_easy`: the tag followed by the encrypted message.
fn secretbox_seal(message: &[u8], nonce: &[u8; NONCE_BYTES], key: &[u8; KEY_BYTES]) -> Option<Vec<u8>> {
    XSalsa20Poly1305::new(&Key::from(*key)).encrypt(&Nonce::from(*nonce), message).ok()
}

/// `crypto_secretbox_open_easy`: the message, when the tag verifies.
fn secretbox_open(ciphertext: &[u8], nonce: &[u8; NONCE_BYTES], key: &[u8; KEY_BYTES]) -> Option<Vec<u8>> {
    if ciphertext.len() < MAC_BYTES {
        return None;
    }
    XSalsa20Poly1305::new(&Key::from(*key)).decrypt(&Nonce::from(*nonce), ciphertext).ok()
}

/// The memory Argon2 works in, `blocks` of 1 KiB, allocated fallibly: `None` when the system will not give it, so a
/// cost too big for the machine is the error Lute raises (or a failed verification), not an abort.
fn workspace(blocks: usize) -> Option<Vec<Block>> {
    let mut memory = Vec::new();
    memory.try_reserve_exact(blocks).ok()?;
    memory.resize(blocks, Block::default());
    Some(memory)
}

/// The raw Argon2 hash of `password` and `salt` at `argon2`'s cost, `length` bytes long, in a workspace allocated
/// fallibly ([`workspace`]).
fn raw_hash(argon2: &Argon2<'_>, password: &[u8], salt: &[u8], length: usize) -> Option<Vec<u8>> {
    let mut memory = workspace(argon2.params().block_count())?;
    let mut out = vec![0u8; length];
    argon2.hash_password_into_with_memory(password, salt, &mut out, &mut memory).ok()?;
    Some(out)
}

/// `crypto_pwhash_str` with the given cost: the NUL-padded 128-byte string.
fn pwhash(password: &[u8], passes: u32, memory_kib: u32, salt: &[u8; PWHASH_SALT_BYTES]) -> Option<Vec<u8>> {
    let params = Params::new(memory_kib, passes, 1, Some(PWHASH_OUTPUT_BYTES)).ok()?;
    let encoded = SaltString::encode_b64(salt).ok()?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params.clone());
    let out = raw_hash(&argon2, password, salt, PWHASH_OUTPUT_BYTES)?;
    let hash = PasswordHash {
        algorithm: Algorithm::Argon2id.ident(),
        version: Some(Version::V0x13.into()),
        params: ParamsString::try_from(&params).ok()?,
        salt: Some(encoded.as_salt()),
        hash: Some(Output::new(&out).ok()?),
    };
    let mut text = hash.to_string().into_bytes();
    if text.len() >= PWHASH_STRBYTES {
        return None;
    }
    text.resize(PWHASH_STRBYTES, 0);
    Some(text)
}

/// `crypto_pwhash_str_verify`: the string up to its first NUL, checked at the cost it records. A cost the machine
/// cannot give the memory for fails to verify.
fn pwhash_verify(stored: &[u8], password: &[u8]) -> bool {
    let end = stored.iter().position(|byte| *byte == 0).unwrap_or(stored.len());
    let Ok(text) = std::str::from_utf8(&stored[..end]) else { return false };
    let Ok(hash) = PasswordHash::new(text) else { return false };
    let (Ok(algorithm), Some(expected), Some(salt)) =
        (Algorithm::try_from(hash.algorithm), hash.hash, hash.salt)
    else {
        return false;
    };
    let version = match hash.version.map(Version::try_from) {
        None => Version::default(),
        Some(Ok(version)) => version,
        Some(Err(_)) => return false,
    };
    let Ok(params) = Params::try_from(&hash) else { return false };
    let mut salt_bytes = [0u8; 64];
    let Ok(salt) = salt.decode_b64(&mut salt_bytes) else { return false };
    let argon2 = Argon2::new(algorithm, version, params);
    raw_hash(&argon2, password, salt, expected.len())
        .and_then(|out| Output::new(&out).ok())
        .is_some_and(|out| out == expected)
}

// ---- the functions ----

fn digest(lua: &Lua, args: &MultiValue) -> LuteResult<Buffer> {
    if args.len() != 2 {
        return Err(count_error("digest", "2 arguments", args.len()));
    }
    let Some(index) = algorithm(&args[0]) else {
        return Err(type_error(1, "digest", "hash function", &args[0]));
    };
    let message = data(lua, &args[1], 2, "digest")?;
    Ok(lua.create_buffer(digest_of(index, &message))?)
}

fn keygen(lua: &Lua, args: &MultiValue) -> LuteResult<Buffer> {
    if !args.is_empty() {
        return Err(count_error("keygen", "no arguments", args.len()));
    }
    Ok(lua.create_buffer(random::<KEY_BYTES>()?)?)
}

/// A buffer's bytes as a fixed-size array, or `None` when it has another length.
fn exact<const N: usize>(buffer: &Buffer) -> Option<[u8; N]> {
    <[u8; N]>::try_from(buffer.to_vec()).ok()
}

fn seal(lua: &Lua, args: &MultiValue) -> LuteResult<Table> {
    if args.len() != 1 && args.len() != 2 {
        return Err(count_error("seal", "1 or 2 arguments", args.len()));
    }
    let message = data(lua, &args[0], 1, "seal")?;
    let (key_buffer, key) = if args.len() == 2 {
        let buffer = buffer_arg(&args[1], 2, "seal")?;
        // Lute's message names `open` here.
        let key = exact::<KEY_BYTES>(&buffer)
            .ok_or_else(|| LuteError::Located(format!("open: key buffer should be {KEY_BYTES} bytes")))?;
        (buffer, key)
    } else {
        let key = random::<KEY_BYTES>()?;
        (lua.create_buffer(key)?, key)
    };
    let nonce = random::<NONCE_BYTES>()?;
    let ciphertext = secretbox_seal(&message, &nonce, &key)
        .ok_or_else(|| LuteError::Located("seal: failed to encrypt the message".to_owned()))?;
    let table = lua.create_table_with_capacity(0, 3)?;
    table.raw_set("ciphertext", lua.create_buffer(ciphertext)?)?;
    table.raw_set("key", key_buffer)?;
    table.raw_set("nonce", lua.create_buffer(nonce)?)?;
    table.set_readonly(true);
    Ok(table)
}

fn open_box(lua: &Lua, args: &MultiValue) -> LuteResult<Buffer> {
    if args.len() != 1 {
        return Err(count_error("open", "1 argument", args.len()));
    }
    let Value::Table(table) = &args[0] else {
        // `lua_getfield` on a non-table: a string finds no field, anything else cannot be indexed.
        return match &args[0] {
            Value::String(_) => Err(type_error(2, "open", "buffer", &Value::Nil)),
            other => {
                Err(LuteError::Located(format!("attempt to index {} with 'ciphertext'", luau_type(other))))
            }
        };
    };
    let ciphertext = buffer_arg(&table.get::<Value>("ciphertext")?, 2, "open")?;
    let nonce = buffer_arg(&table.get::<Value>("nonce")?, 3, "open")?;
    let nonce = exact::<NONCE_BYTES>(&nonce)
        .ok_or_else(|| LuteError::Located(format!("open: nonce buffer should be {NONCE_BYTES} bytes")))?;
    let key = buffer_arg(&table.get::<Value>("key")?, 4, "open")?;
    let key = exact::<KEY_BYTES>(&key)
        .ok_or_else(|| LuteError::Located(format!("open: key buffer should be {KEY_BYTES} bytes")))?;
    let message = secretbox_open(&ciphertext.to_vec(), &nonce, &key)
        .ok_or_else(|| LuteError::Located("open: failed to verify the message".to_owned()))?;
    Ok(lua.create_buffer(message)?)
}

fn password_hash(lua: &Lua, args: &MultiValue) -> LuteResult<Buffer> {
    if args.len() != 1 {
        return Err(count_error("hash", "1 arguments", args.len()));
    }
    let password = string_arg(lua, &args[0], 1, "hash")?;
    let salt = random::<PWHASH_SALT_BYTES>()?;
    let hash = pwhash(&password, PWHASH_PASSES, PWHASH_MEMORY_KIB, &salt)
        .ok_or_else(|| LuteError::Located("hash: hit memory limit for password hashing".to_owned()))?;
    Ok(lua.create_buffer(hash)?)
}

fn password_verify(lua: &Lua, args: &MultiValue) -> LuteResult<bool> {
    if args.len() != 2 {
        return Err(count_error("hash", "2 arguments", args.len()));
    }
    let stored = buffer_arg(&args[0], 1, "verify")?;
    let password = string_arg(lua, &args[1], 2, "verify")?;
    Ok(pwhash_verify(&stored.to_vec(), &password))
}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let crypto = lua.create_table()?;
    crypto.raw_set("digest", function(lua, |lua, args: MultiValue| digest(lua, &args))?)?;

    let hash = lua.create_table()?;
    for (index, name) in HASHES.iter().enumerate() {
        hash.raw_set(*name, handle(index))?;
    }
    hash.set_readonly(true);
    crypto.raw_set("hash", hash)?;

    let secretbox = lua.create_table()?;
    secretbox.raw_set("keygen", function(lua, |lua, args: MultiValue| keygen(lua, &args))?)?;
    secretbox.raw_set("seal", function(lua, |lua, args: MultiValue| seal(lua, &args))?)?;
    secretbox.raw_set("open", function(lua, |lua, args: MultiValue| open_box(lua, &args))?)?;
    secretbox.set_readonly(true);
    crypto.raw_set("secretbox", secretbox)?;

    let password = lua.create_table()?;
    password.raw_set("hash", function(lua, |lua, args: MultiValue| password_hash(lua, &args))?)?;
    password.raw_set("verify", function(lua, |lua, args: MultiValue| password_verify(lua, &args))?)?;
    password.set_readonly(true);
    crypto.raw_set("password", password)?;

    crypto.set_readonly(true);
    Ok(crypto)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::format_collect)]
    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn digests_match_the_published_vectors() {
        // RFC 1321, FIPS 180-4 and RFC 7693 (and the empty BLAKE2b-256).
        assert_eq!(hex(&digest_of(0, b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex(&digest_of(1, b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            hex(&digest_of(2, b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&digest_of(3, b"abc")),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
        assert_eq!(
            hex(&digest_of(4, b"abc")),
            "bddd813c634239723171ef3fee98579b94964e3bb1cb3e427262c8c068d52319"
        );
        assert_eq!(
            hex(&digest_of(4, b"")),
            "0e5751c026e543b2e8ab2eb06099daa1d1e5df47778f7787faab45cdf12fe3a8"
        );
    }

    #[test]
    fn secretbox_is_libsodiums() {
        let key: [u8; KEY_BYTES] = std::array::from_fn(|i| u8::try_from(i).unwrap_or(0));
        let nonce: [u8; NONCE_BYTES] = std::array::from_fn(|i| u8::try_from(i).unwrap_or(0));
        let sealed = secretbox_seal(b"hello", &nonce, &key).unwrap_or_default();
        // libsodium 1.0.x: crypto_secretbox_easy("hello", nonce 0..24, key 0..32).
        assert_eq!(hex(&sealed), "6698275b38ecb8df145509d9a09b0210369a5423a8");
        assert_eq!(secretbox_open(&sealed, &nonce, &key), Some(b"hello".to_vec()));
        let mut tampered = sealed;
        tampered[MAC_BYTES] ^= 1;
        assert_eq!(secretbox_open(&tampered, &nonce, &key), None);
        assert_eq!(secretbox_open(&[0; 3], &nonce, &key), None);
    }

    #[test]
    fn password_hashes_are_libsodiums_string_form() {
        let salt = [7u8; PWHASH_SALT_BYTES];
        let stored = pwhash(b"correct horse", 1, 64, &salt).unwrap_or_default();
        assert_eq!(stored.len(), PWHASH_STRBYTES);
        let end = stored.iter().position(|byte| *byte == 0).unwrap_or(0);
        let text = String::from_utf8_lossy(&stored[..end]).into_owned();
        assert!(text.starts_with("$argon2id$v=19$m=64,t=1,p=1$"), "{text}");
        assert!(pwhash_verify(&stored, b"correct horse"));
        assert!(!pwhash_verify(&stored, b"battery staple"));
        assert!(!pwhash_verify(b"not a hash", b"x"));
    }

    #[test]
    fn password_verify_accepts_a_libsodium_string() {
        // Made by libsodium's `crypto_pwhash_str` (opslimit 3, memlimit 8 MiB) for "correct horse".
        let stored = b"$argon2id$v=19$m=8192,t=3,p=1$NnuVI9labHhy6MSZ0b4CuQ$jCLlvW5OpqYu0KPhP2GPbI+qwF/mgeh476HwgajtOo0";
        assert!(pwhash_verify(stored, b"correct horse"));
        assert!(!pwhash_verify(stored, b"correct horsf"));
        // And the other way: the string this crate makes for the same salt and cost is libsodium's, byte for byte.
        let salt = [54, 123, 149, 35, 217, 90, 108, 120, 114, 232, 196, 153, 209, 190, 2, 185];
        let mine = pwhash(b"correct horse", 3, 8192, &salt).unwrap_or_default();
        assert_eq!(&mine[..stored.len()], stored);
        assert!(mine[stored.len()..].iter().all(|byte| *byte == 0));
    }

    /// Runs `code` with `crypto` set to the module's table and returns its string result.
    fn run(code: &str) -> mlua::Result<String> {
        let lua = Lua::new();
        lua.globals().set("crypto", open(&lua)?)?;
        lua.load(code).eval::<String>()
    }

    /// What `pcall` catches from `call`, with its type.
    fn raised(call: &str) -> mlua::Result<String> {
        run(&format!("local ok, e = pcall(function() {call} end) return type(e) .. ':' .. tostring(e)"))
    }

    #[test]
    fn the_functions_work_through_the_engine() -> mlua::Result<()> {
        let text = run(r#"
            local sha = crypto.digest(crypto.hash.sha256, "abc")
            local blake = crypto.digest(crypto.hash.blake2b256, buffer.fromstring("abc"))
            local key = crypto.secretbox.keygen()
            local boxed = crypto.secretbox.seal("hello", key)
            local fresh = crypto.secretbox.seal("hello")
            local opened = crypto.secretbox.open(boxed)
            local reopened = crypto.secretbox.open(fresh)
            return table.concat({
                buffer.len(sha), buffer.len(blake), buffer.len(key),
                buffer.tostring(opened), buffer.tostring(reopened),
                tostring(rawequal(boxed.key, key)), buffer.len(boxed.nonce),
                tostring(crypto.password.verify(buffer.create(128), "x")),
            }, "|")"#)?;
        assert_eq!(text, "32|32|32|hello|hello|true|24|false");
        Ok(())
    }

    #[test]
    fn a_wrong_call_is_worded_as_lute_words_it() -> mlua::Result<()> {
        let sealed = "{ ciphertext = buffer.create(20), nonce = buffer.create(24)";
        let cases = [
            ("crypto.digest(crypto.hash.md5)".to_owned(), "digest: expected 2 arguments, but got 1"),
            (
                "crypto.digest(1, 'x')".to_owned(),
                "invalid argument #1 to 'digest' (hash function expected, got number)",
            ),
            (
                "crypto.digest(crypto.hash.md5, true)".to_owned(),
                "invalid argument #2 to 'digest' (string or buffer expected, got boolean)",
            ),
            ("crypto.secretbox.keygen(1)".to_owned(), "keygen: expected no arguments, but got 1"),
            ("crypto.secretbox.seal()".to_owned(), "seal: expected 1 or 2 arguments, but got 0"),
            (
                "crypto.secretbox.seal('m', buffer.create(3))".to_owned(),
                "open: key buffer should be 32 bytes",
            ),
            (
                "crypto.secretbox.seal('m', 'k')".to_owned(),
                "invalid argument #2 to 'seal' (buffer expected, got string)",
            ),
            ("crypto.secretbox.open()".to_owned(), "open: expected 1 argument, but got 0"),
            (
                "crypto.secretbox.open('x')".to_owned(),
                "invalid argument #2 to 'open' (buffer expected, got no value)",
            ),
            ("crypto.secretbox.open(true)".to_owned(), "attempt to index boolean with 'ciphertext'"),
            // Luau calls integers and other numbers alike `number`, as Lute's message does
            ("crypto.secretbox.open(1)".to_owned(), "attempt to index number with 'ciphertext'"),
            ("crypto.secretbox.open(1.5)".to_owned(), "attempt to index number with 'ciphertext'"),
            (
                format!("crypto.secretbox.open({sealed}, key = buffer.create(3) }})"),
                "open: key buffer should be 32 bytes",
            ),
            (
                "crypto.secretbox.open({ ciphertext = buffer.create(20), nonce = buffer.create(3) })"
                    .to_owned(),
                "open: nonce buffer should be 24 bytes",
            ),
            (
                format!("crypto.secretbox.open({sealed}, key = buffer.create(32) }})"),
                "open: failed to verify the message",
            ),
            ("crypto.password.hash()".to_owned(), "hash: expected 1 arguments, but got 0"),
            (
                "crypto.password.hash({})".to_owned(),
                "invalid argument #1 to 'hash' (string expected, got table)",
            ),
            ("crypto.password.verify('x')".to_owned(), "hash: expected 2 arguments, but got 1"),
            (
                "crypto.password.verify('x', 'y')".to_owned(),
                "invalid argument #1 to 'verify' (buffer expected, got string)",
            ),
            (
                "crypto.password.verify(buffer.create(1), {})".to_owned(),
                "invalid argument #2 to 'verify' (string expected, got table)",
            ),
        ];
        for (call, message) in cases {
            let text = raised(&call)?;
            assert!(text.starts_with("string:") && text.ends_with(message), "{call}: {text}");
        }
        Ok(())
    }

    /// A number is taken as its string form, as Lute's `lua_isstring` takes it.
    #[test]
    fn a_number_is_taken_as_its_string_form() -> mlua::Result<()> {
        let text = run(r#"
            local function same(a, b) return buffer.tostring(a) == buffer.tostring(b) end
            local md5 = crypto.hash.md5
            return table.concat({
                tostring(same(crypto.digest(md5, 1), crypto.digest(md5, "1"))),
                tostring(same(crypto.digest(md5, 1.5), crypto.digest(md5, "1.5"))),
                buffer.tostring(crypto.secretbox.open(crypto.secretbox.seal(12))),
                tostring(crypto.password.verify(buffer.create(128), 7)),
                tostring(crypto.password.verify(crypto.password.hash(7), "7")),
                tostring(crypto.password.verify(crypto.password.hash("7"), "8")),
            }, "|")"#)?;
        assert_eq!(text, "true|true|12|false|true|false");
        Ok(())
    }

    /// A workspace the system will not give is `None`, so hashing raises Lute's memory-limit error and verifying
    /// fails, rather than the process aborting.
    #[test]
    fn a_workspace_too_big_to_allocate_is_refused_not_an_abort() {
        assert!(workspace(usize::MAX / 512).is_none());
        assert_eq!(workspace(8).map(|memory| memory.len()), Some(8));
    }
}

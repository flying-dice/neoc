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
//! A ciphertext shorter than the 16-byte tag makes Lute's C++ size the plaintext buffer as a negative length: `open`
//! raises `memory allocation error: block too big`, and so does neoc.
//!
//! Known differences: Lute leaves the table `crypto.hash` writable (its definition freezes it); neoc freezes it, as the
//! definition says (`.issues/lute/the-crypto-hash-table-is-writable.md`). Lute reports a failed `crypto_pwhash_str` as
//! "hit memory limit for password hashing"; neoc says the same for any failure.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use argon2::password_hash::{Output, ParamsString, PasswordHash, SaltString};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use blake2::Blake2b;
use blake2::digest::consts::U32;
use crypto_secretbox::aead::{Aead as _, KeyInit as _};
use crypto_secretbox::{Key, Nonce, XSalsa20Poly1305};
use md5::{Digest as _, Md5};
use neoc_vm_core::lute::{LuteError, LuteResult, function, type_of};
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

/// `luaL_typeerrorL`: `invalid argument #<n> to '<function>' (<expected> expected, got <type>)`. Every call reaches an
/// argument check with the value on the stack (an explicit `nil` included), so a missing value is never "no value".
fn type_error(index: usize, function: &str, expected: &str, got: &Value) -> LuteError {
    neoc_vm_core::lute::type_error(Some(got), index, function, expected)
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

/// `crypto_secretbox_open_easy`: the message, when the tag verifies (a ciphertext shorter than the tag cannot).
fn secretbox_open(ciphertext: &[u8], nonce: &[u8; NONCE_BYTES], key: &[u8; KEY_BYTES]) -> Option<Vec<u8>> {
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
    // At most 111 bytes (`m=4294967295,t=4294967295`, a 16-byte salt, a 32-byte hash): the buffer always holds it.
    let mut text = hash.to_string().into_bytes();
    text.resize(PWHASH_STRBYTES, 0);
    Some(text)
}

/// An encoded hash libsodium would verify: the cost it records, its salt and the hash it expects.
struct Stored {
    argon2: Argon2<'static>,
    salt: Vec<u8>,
    expected: Output,
}

/// Reads `$argon2id$v=19$m=<kib>,t=<passes>,p=<lanes>$<salt>$<hash>` as libsodium's `crypto_pwhash_str_verify` does:
/// `argon2id` or `argon2i` (not `argon2d`), the version 19 stated, and the three costs named in that order.
fn parse_stored(text: &str) -> Option<Stored> {
    let hash = PasswordHash::new(text).ok()?;
    let algorithm =
        Algorithm::try_from(hash.algorithm).ok().filter(|algorithm| *algorithm != Algorithm::Argon2d)?;
    if hash.version != Some(Version::V0x13.into())
        || !hash.params.iter().map(|(key, _)| key.as_str()).eq(["m", "t", "p"])
    {
        return None;
    }
    let params = Params::try_from(&hash).ok()?;
    let mut salt = [0u8; 64];
    let salt = hash.salt?.decode_b64(&mut salt).ok()?.to_vec();
    Some(Stored { argon2: Argon2::new(algorithm, Version::V0x13, params), salt, expected: hash.hash? })
}

/// `crypto_pwhash_str_verify`: the string up to its first NUL, checked at the cost it records. A cost the machine
/// cannot give the memory for fails to verify.
fn pwhash_verify(stored: &[u8], password: &[u8]) -> bool {
    let end = stored.iter().position(|byte| *byte == 0).unwrap_or(stored.len());
    let Ok(text) = std::str::from_utf8(&stored[..end]) else { return false };
    let Some(stored) = parse_stored(text) else { return false };
    raw_hash(&stored.argon2, password, &stored.salt, stored.expected.len())
        .and_then(|out| Output::new(&out).ok())
        .is_some_and(|out| out == stored.expected)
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
        // coverage-excluded: XSalsa20-Poly1305 fails only for a message beyond the cipher's length limit, which no machine holds in a Luau buffer.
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
            // The engine's own error, from a C function: no position (`luaG_runerror`).
            other => Err(LuteError::Plain(format!("attempt to index {} with 'ciphertext'", type_of(other)))),
        };
    };
    let ciphertext = buffer_arg(&table.get::<Value>("ciphertext")?, 2, "open")?;
    let nonce = buffer_arg(&table.get::<Value>("nonce")?, 3, "open")?;
    let nonce = exact::<NONCE_BYTES>(&nonce)
        .ok_or_else(|| LuteError::Located(format!("open: nonce buffer should be {NONCE_BYTES} bytes")))?;
    let key = buffer_arg(&table.get::<Value>("key")?, 4, "open")?;
    let key = exact::<KEY_BYTES>(&key)
        .ok_or_else(|| LuteError::Located(format!("open: key buffer should be {KEY_BYTES} bytes")))?;
    let ciphertext = ciphertext.to_vec();
    if ciphertext.len() < MAC_BYTES {
        // Lute sizes the plaintext buffer as `length - 16`, which wraps: the engine refuses the allocation, in its own
        // words and without a position (a C function's `luaG_runerror`).
        return Err(LuteError::Plain("memory allocation error: block too big".to_owned()));
    }
    let message = secretbox_open(&ciphertext, &nonce, &key)
        .ok_or_else(|| LuteError::Located("open: failed to verify the message".to_owned()))?;
    Ok(lua.create_buffer(message)?)
}

fn password_hash(lua: &Lua, args: &MultiValue) -> LuteResult<Buffer> {
    if args.len() != 1 {
        return Err(count_error("hash", "1 arguments", args.len()));
    }
    let password = string_arg(lua, &args[0], 1, "hash")?;
    Ok(lua.create_buffer(hash_at(&password, PWHASH_PASSES, PWHASH_MEMORY_KIB)?)?)
}

/// `lua_pwhash` at a given cost: the 128-byte hash, or Lute's error when libsodium could not hash. The cost is a
/// parameter so a unit test can make the hashing fail on every system (a cost libsodium refuses), where the fixed
/// sensitive cost fails only on Linux under an address-space limit.
fn hash_at(password: &[u8], passes: u32, memory_kib: u32) -> LuteResult<Vec<u8>> {
    let salt = random::<PWHASH_SALT_BYTES>()?;
    pwhash(password, passes, memory_kib, &salt)
        // coverage-unit-only except linux: the built binary hashes at the fixed 1 GiB sensitive cost, and the allocation fails only under an address-space limit, which Linux enforces (a container under `ulimit -v`, the scenario "A hash that cannot get its memory is refused in Lute's words") and macOS and Windows do not, where the system kills the process or pages instead. Unit test: `tests::a_hash_that_cannot_be_made_is_lutes_memory_limit_error`
        .ok_or_else(|| LuteError::Located("hash: hit memory limit for password hashing".to_owned()))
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
#[path = "lib_tests.rs"]
mod tests;

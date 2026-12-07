//! Unit tests of `lib.rs`: the algorithms against published vectors, and each call variant by variant.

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
    assert_eq!(hex(&digest_of(4, b"")), "0e5751c026e543b2e8ab2eb06099daa1d1e5df47778f7787faab45cdf12fe3a8");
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
    let stored =
        b"$argon2id$v=19$m=8192,t=3,p=1$NnuVI9labHhy6MSZ0b4CuQ$jCLlvW5OpqYu0KPhP2GPbI+qwF/mgeh476HwgajtOo0";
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
        ("crypto.secretbox.seal('m', buffer.create(3))".to_owned(), "open: key buffer should be 32 bytes"),
        (
            "crypto.secretbox.seal('m', 'k')".to_owned(),
            "invalid argument #2 to 'seal' (buffer expected, got string)",
        ),
        ("crypto.secretbox.open()".to_owned(), "open: expected 1 argument, but got 0"),
        ("crypto.secretbox.open('x')".to_owned(), "invalid argument #2 to 'open' (buffer expected, got nil)"),
        ("crypto.secretbox.open(true)".to_owned(), "attempt to index boolean with 'ciphertext'"),
        // Luau calls integers and other numbers alike `number`, as Lute's message does
        ("crypto.secretbox.open(1)".to_owned(), "attempt to index number with 'ciphertext'"),
        ("crypto.secretbox.open(1.5)".to_owned(), "attempt to index number with 'ciphertext'"),
        (
            format!("crypto.secretbox.open({sealed}, key = buffer.create(3) }})"),
            "open: key buffer should be 32 bytes",
        ),
        (
            "crypto.secretbox.open({ ciphertext = buffer.create(20), nonce = buffer.create(3) })".to_owned(),
            "open: nonce buffer should be 24 bytes",
        ),
        (
            format!("crypto.secretbox.open({sealed}, key = buffer.create(32) }})"),
            "open: failed to verify the message",
        ),
        ("crypto.password.hash()".to_owned(), "hash: expected 1 arguments, but got 0"),
        ("crypto.password.hash({})".to_owned(), "invalid argument #1 to 'hash' (string expected, got table)"),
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

/// Lute sizes the plaintext as `length - 16`, which wraps for a ciphertext shorter than the tag: the engine refuses the
/// allocation in its own words, with no position.
#[test]
fn a_ciphertext_shorter_than_the_tag_is_the_engines_allocation_error() -> mlua::Result<()> {
    for length in [0, 3, 15] {
        let text = raised(&format!(
            "crypto.secretbox.open({{ ciphertext = buffer.create({length}), nonce = buffer.create(24), key = buffer.create(32) }})"
        ))?;
        assert_eq!(text, "string:memory allocation error: block too big", "{length}");
    }
    // sixteen bytes is an empty message with a tag that does not verify
    let text = raised(
        "crypto.secretbox.open({ ciphertext = buffer.create(16), nonce = buffer.create(24), key = buffer.create(32) })",
    )?;
    assert!(text.ends_with("open: failed to verify the message"), "{text}");
    Ok(())
}

/// Indexing a value that is not a table is the engine's own error, with no position: the whole message is the line.
#[test]
fn indexing_a_value_that_is_not_a_table_has_no_position() -> mlua::Result<()> {
    for (call, message) in [
        ("crypto.secretbox.open(true)", "attempt to index boolean with 'ciphertext'"),
        ("crypto.secretbox.open(nil)", "attempt to index nil with 'ciphertext'"),
        ("crypto.secretbox.open(1)", "attempt to index number with 'ciphertext'"),
    ] {
        assert_eq!(raised(call)?, format!("string:{message}"), "{call}");
    }
    Ok(())
}

/// Lute freezes `crypto`, `secretbox` and `password`; its `hash` table is writable there (an issue), frozen here as
/// the definition says.
#[test]
fn every_table_of_the_module_is_frozen() -> mlua::Result<()> {
    for table in ["crypto", "crypto.hash", "crypto.secretbox", "crypto.password"] {
        assert!(
            raised(&format!("{table}.extra = 1"))?.ends_with("attempt to modify a readonly table"),
            "{table}"
        );
    }
    let text = run("local box = crypto.secretbox.seal('m') return tostring(table.isfrozen(box))")?;
    assert_eq!(text, "true");
    Ok(())
}

/// An Argon2 string is verified as libsodium's `crypto_pwhash_str_verify` does, the cases below as the pinned Lute
/// answers them: `argon2id` and `argon2i` with the version 19 stated and `m`, `t`, `p` in that order.
#[test]
fn only_the_strings_libsodium_verifies_verify() {
    const SALT_AND_HASH: &str = "NnuVI9labHhy6MSZ0b4CuQ$jCLlvW5OpqYu0KPhP2GPbI+qwF/mgeh476HwgajtOo0";
    let with = |head: &str| format!("{head}${SALT_AND_HASH}");
    let accepted = [
        with("$argon2id$v=19$m=8192,t=3,p=1"),
        // made with the `argon2i` algorithm for the same password and an all-9 salt
        "$argon2i$v=19$m=8192,t=3,p=1$CQkJCQkJCQkJCQkJCQkJCQ$FbM9Jb3cPo83YbnYaQS7nSaKrHdKtDKgGKHujDWTlmU"
            .to_owned(),
    ];
    for stored in accepted {
        assert!(pwhash_verify(stored.as_bytes(), b"correct horse"), "{stored}");
        assert!(!pwhash_verify(stored.as_bytes(), b"correct horsf"), "{stored}");
    }
    let refused = [
        // `argon2d`, the version stated as 16 or 20 or not at all, the costs out of order or one missing
        "$argon2d$v=19$m=8192,t=3,p=1$CQkJCQkJCQkJCQkJCQkJCQ$EORE4hoIuumWkOIiE651QuIUFIvYSgWh5B/MnhGZ2W4"
            .to_owned(),
        "$argon2id$v=16$m=8192,t=3,p=1$CQkJCQkJCQkJCQkJCQkJCQ$IYOZ8iXAGqZA52gbax36ZDkmSR9iyQ+gGxYp9wjPJfE"
            .to_owned(),
        with("$argon2id$v=20$m=8192,t=3,p=1"),
        with("$argon2id$m=8192,t=3,p=1"),
        with("$argon2id$v=19$t=3,m=8192,p=1"),
        with("$argon2id$v=19$m=8192,t=3"),
        with("$argon2id$v=19$m=8192,t=3,p=1,x=1"),
        // a cost below libsodium's minimum, a salt below its minimum, a string with an extra field or no hash
        with("$argon2id$v=19$m=4,t=3,p=1"),
        with("$argon2id$v=19$m=8192,t=0,p=1"),
        "$argon2id$v=19$m=8192,t=3,p=1$CQkJCQk$jCLlvW5OpqYu0KPhP2GPbI+qwF/mgeh476HwgajtOo0".to_owned(),
        format!("{}$extra", with("$argon2id$v=19$m=8192,t=3,p=1")),
        "$argon2id$v=19$m=8192,t=3,p=1$CQkJCQkJCQkJCQkJCQkJCQ".to_owned(),
        // not an Argon2 string
        String::new(),
        "hello".to_owned(),
    ];
    for stored in refused {
        assert!(!pwhash_verify(stored.as_bytes(), b"correct horse"), "{stored}");
    }
    // text that is not UTF-8 is not an Argon2 string either
    assert!(!pwhash_verify(b"$argon2id$v=19$m=8192,t=3,p=1$\xff$x", b"correct horse"));
    // a string that ends at its first NUL, as libsodium reads it (the rest of the 128 bytes is padding)
    let mut padded = with("$argon2id$v=19$m=8192,t=3,p=1").into_bytes();
    padded.resize(PWHASH_STRBYTES, 0);
    assert!(pwhash_verify(&padded, b"correct horse"));
}

/// When hashing cannot be done (libsodium returns an error), `hash` raises Lute's memory-limit error. The sensitive
/// cost never fails on a machine that holds 1 GiB, so a cost libsodium refuses (no memory at all) stands in.
#[test]
fn a_hash_that_cannot_be_made_is_lutes_memory_limit_error() {
    let LuteError::Located(message) = hash_at(b"x", 1, 0).unwrap_err() else { panic!("not a located error") };
    assert_eq!(message, "hash: hit memory limit for password hashing");
    assert_eq!(hash_at(b"x", 1, 64).map(|hash| hash.len()).ok(), Some(PWHASH_STRBYTES));
}

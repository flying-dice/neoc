//! Single-file executables: `@neoc/compile`.
//!
//! `bundle` packages a Lua source file into a standalone executable: a copy of the running `neoc` binary with the
//! source appended, which the binary finds and runs when it starts ([`detect_embedded_from`]). Modelled on
//! [Bun.build](https://bun.sh/docs/bundler): called from a build script, not from a command line.
//!
//! ## Trailer format
//!
//! ```text
//! [0..7]   magic   b"NEOC_BL" (7 bytes)
//! [7]      version u8 0x01 (the payload is the source) or 0x02 (the payload has a header, see below)
//! [8..16]  offset  u64 little-endian: byte offset of payload start
//! [16..20] length  u32 little-endian: byte length of payload
//! ```
//! Total: 20 bytes, the last 20 of the file.
//!
//! A version 2 payload is `[u32 LE n][n bytes: a JSON header][source][native libraries]`. The header is
//! `{"allow": [module names], "natives": [{"file": name, "len": bytes}]}`: the modules the executable may `require`,
//! which it never asks anyone to widen, and the native libraries it carries, whose bytes follow the source in the order
//! listed (`neoc compile` writes them; the executable extracts them when it starts). A version 1 payload (every
//! executable built before permissions) is the source alone and runs with every module, as it always did. A script
//! that builds an executable on an engine with a require policy gets version 2 with the modules that policy has
//! granted; on an engine without one, version 1.
//!
//! The module reads and writes whatever paths it is given: an embedder that runs scripts it does not trust leaves
//! it out of what it offers (`PackageConfig::allowing`).
//!
//! The API's rules:
//! - A failure is a typed `BundleError` (`entrypoint_unreadable`, `stub_unreadable`, `too_large`, `output_unwritable`)
//!   with the path and the operating system's reason.
//! - A field that does not exist is refused with the other wrong arguments.

// What mlua-ir's macros imply, for the module below: a script's value is read before the call, so a function
// takes it owned (`needless_pass_by_value`); a module is named after what it exposes (`module_inception`); and the
// macro creates async functions itself, which the `host` runs as lifecycle leaves (`disallowed_methods`).
#![allow(
    clippy::needless_pass_by_value,
    clippy::module_inception,
    clippy::disallowed_methods,
    clippy::must_use_candidate,
    clippy::return_self_not_must_use
)]

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use compile::BundleError;

// ---------------------------------------------------------------------------
// Trailer constants: shared between the bundler and the startup detector.
// ---------------------------------------------------------------------------

pub(crate) const TRAILER_MAGIC: &[u8; 7] = b"NEOC_BL";
pub(crate) const TRAILER_VERSION: u8 = 0x01;
/// The trailer version whose payload starts with a header: the module allowlist and the native libraries carried.
pub(crate) const TRAILER_VERSION_ALLOW: u8 = 0x02;
pub(crate) const TRAILER_SIZE: u64 = 20;
const TRAILER_LEN: usize = 20;
/// How much of the stub is read and written at once where the operating system does not copy it itself.
const COPY_CHUNK: usize = 1 << 20;

// ---------------------------------------------------------------------------
// Startup detection: called by the binary on every launch.
// ---------------------------------------------------------------------------

/// Why a file that ends in the trailer's magic has no payload to run.
#[derive(Debug, PartialEq)]
pub enum TrailerError {
    UnknownVersion(u8),
    CorruptBounds {
        offset: u64,
        length: u32,
        file_len: u64,
    },
    /// A version 2 payload whose header is cut short, is not what a header is, or lists more than the payload holds.
    CorruptHeader,
}

#[derive(Clone, Copy)]
struct TrailerHeader {
    version: u8,
    offset: u64,
    length: u32,
}

/// Parse the last 20 bytes of `bytes` as a trailer.
///
/// - `Ok(Some(header))`: the magic and a supported version.
/// - `Ok(None)`: no magic, or fewer than 20 bytes.
/// - `Err(version)`: the magic, with a version this build does not know.
fn parse_trailer(bytes: &[u8]) -> Result<Option<TrailerHeader>, u8> {
    let Some(start) = bytes.len().checked_sub(TRAILER_LEN) else {
        return Ok(None);
    };
    let trailer = &bytes[start..];
    if trailer[0..7] != *TRAILER_MAGIC {
        return Ok(None);
    }
    let version = trailer[7];
    if version != TRAILER_VERSION && version != TRAILER_VERSION_ALLOW {
        return Err(version);
    }
    // `trailer` is exactly 20 bytes, so these fixed-width reads cannot truncate.
    let mut offset_bytes = [0u8; 8];
    offset_bytes.copy_from_slice(&trailer[8..16]);
    let mut length_bytes = [0u8; 4];
    length_bytes.copy_from_slice(&trailer[16..20]);
    Ok(Some(TrailerHeader {
        version,
        offset: u64::from_le_bytes(offset_bytes),
        length: u32::from_le_bytes(length_bytes),
    }))
}

/// The length of an open file and its last 20 bytes, or `None` if the file is shorter than a trailer or a seek or
/// read fails: all of which mean "no embedded payload", as for a plain binary.
fn read_trailer_bytes(f: &mut std::fs::File) -> Option<(u64, [u8; TRAILER_LEN])> {
    let file_len = f.seek(SeekFrom::End(0)).ok()?;
    let start = file_len.checked_sub(TRAILER_SIZE)?;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut trailer = [0u8; TRAILER_LEN];
    f.read_exact(&mut trailer).ok()?;
    Some((file_len, trailer))
}

/// Check a trailer's bounds against the file's length, then read the payload out. A trailer whose offset and
/// length overrun the file is `CorruptBounds`; a seek or read that fails past that check is "no payload".
fn extract_payload(
    f: &mut std::fs::File,
    header: TrailerHeader,
    file_len: u64,
) -> Result<Option<Vec<u8>>, TrailerError> {
    let TrailerHeader { offset, length, .. } = header;
    // widened: a malformed trailer must not wrap
    let end = u128::from(offset) + u128::from(length) + u128::from(TRAILER_SIZE);
    let (true, Ok(len)) = (end <= u128::from(file_len), usize::try_from(length)) else {
        return Err(TrailerError::CorruptBounds { offset, length, file_len });
    };
    if f.seek(SeekFrom::Start(offset)).is_err() {
        return Ok(None);
    }
    let mut payload = vec![0u8; len];
    if f.read_exact(&mut payload).is_err() {
        return Ok(None);
    }
    Ok(Some(payload))
}

/// The source of the payload [`detect_embedded_from`] finds: what the trailer tests read.
#[cfg(test)]
fn detect_embedded_payload_from(exe: &Path) -> Result<Option<Vec<u8>>, TrailerError> {
    Ok(detect_embedded_from(exe)?.map(|embedded| embedded.source))
}

/// A native library an executable carries: its file's name (`libx.dylib`) and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Native {
    pub file: String,
    pub bytes: Vec<u8>,
}

/// What a compiled executable carries: the script, the modules it may load, and the native libraries it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Embedded {
    /// The Lua source the executable runs.
    pub source: Vec<u8>,
    /// The modules the script may `require`; `None` for an executable built before permissions, which loads any.
    pub allow: Option<Vec<String>>,
    /// The native libraries the script's modules are in; none for an executable built before there were any.
    pub natives: Vec<Native>,
}

/// What a version 2 payload starts with.
#[derive(serde::Serialize, serde::Deserialize)]
struct Header {
    allow: Vec<String>,
    #[serde(default)]
    natives: Vec<NativeEntry>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct NativeEntry {
    file: String,
    len: usize,
}

/// Detect and read an embedded payload from the binary at `exe`, with the allowlist and libraries a version 2 payload
/// carries.
///
/// - `Ok(Some(payload))`: a valid trailer, and the payload it points at.
/// - `Ok(None)`: no magic; this is a plain binary.
///
/// # Errors
/// The magic matched but the trailer is malformed, or its header is.
pub fn detect_embedded_from(exe: &Path) -> Result<Option<Embedded>, TrailerError> {
    let Ok(mut f) = std::fs::File::open(exe) else {
        return Ok(None);
    };
    let Some((file_len, trailer)) = read_trailer_bytes(&mut f) else {
        return Ok(None);
    };
    let header = match parse_trailer(&trailer) {
        Ok(Some(header)) => header,
        Ok(None) => return Ok(None),
        Err(version) => return Err(TrailerError::UnknownVersion(version)),
    };
    let version = header.version;
    let Some(payload) = extract_payload(&mut f, header, file_len)? else {
        return Ok(None);
    };
    if version == TRAILER_VERSION {
        return Ok(Some(Embedded { source: payload, allow: None, natives: Vec::new() }));
    }
    split_header(&payload).map(Some)
}

/// A version 2 payload split into its header's parts and its source.
fn split_header(payload: &[u8]) -> Result<Embedded, TrailerError> {
    let corrupt = || TrailerError::CorruptHeader;
    let head: [u8; 4] = payload.get(..4).and_then(|head| head.try_into().ok()).ok_or_else(corrupt)?;
    let end = 4usize.checked_add(u32::from_le_bytes(head) as usize).ok_or_else(corrupt)?;
    let header: Header =
        serde_json::from_slice(payload.get(4..end).ok_or_else(corrupt)?).map_err(|_| corrupt())?;
    let carried = header
        .natives
        .iter()
        .try_fold(0usize, |sum, native| sum.checked_add(native.len))
        .ok_or_else(corrupt)?;
    let source_end =
        payload.len().checked_sub(carried).filter(|source_end| *source_end >= end).ok_or_else(corrupt)?;
    // the libraries are the last `carried` bytes, so each `split_at` below is inside them
    let mut rest = &payload[source_end..];
    let natives = header
        .natives
        .into_iter()
        .map(|native| {
            let (bytes, after) = rest.split_at(native.len);
            rest = after;
            Native { file: native.file, bytes: bytes.to_vec() }
        })
        .collect();
    Ok(Embedded { source: payload[end..source_end].to_vec(), allow: Some(header.allow), natives })
}

/// A version 2 payload: the header, the source, then the libraries.
fn join_header(allowed: &Allowed<'_>, source: &[u8]) -> Result<Vec<u8>, BundleError> {
    let header = Header {
        allow: allowed.allow.to_vec(),
        natives: allowed
            .natives
            .iter()
            .map(|native| NativeEntry { file: native.file.clone(), len: native.bytes.len() })
            .collect(),
    };
    let list = serde_json::to_vec(&header).map_err(|_| BundleError::TooLarge)?;
    let len = u32::try_from(list.len()).map_err(|_| BundleError::TooLarge)?;
    let mut payload = len.to_le_bytes().to_vec();
    payload.extend_from_slice(&list);
    payload.extend_from_slice(source);
    for native in allowed.natives {
        payload.extend_from_slice(&native.bytes);
    }
    Ok(payload)
}

// ---------------------------------------------------------------------------
// Bundling.
// ---------------------------------------------------------------------------

/// Append `payload` and its trailer to a writer. `stub_len` is the length of the stub already written: the
/// payload's offset.
fn write_trailer(f: &mut impl Write, payload: &[u8], stub_len: u64) -> Result<(), BundleError> {
    write_trailer_as(f, payload, stub_len, TRAILER_VERSION)
}

fn write_trailer_as(
    f: &mut impl Write,
    payload: &[u8],
    stub_len: u64,
    version: u8,
) -> Result<(), BundleError> {
    let length = u32::try_from(payload.len()).map_err(|_| BundleError::TooLarge)?;
    let written = (|| {
        f.write_all(payload)?;
        f.write_all(TRAILER_MAGIC)?;
        f.write_all(&[version])?;
        f.write_all(&stub_len.to_le_bytes())?;
        f.write_all(&length.to_le_bytes())
    })();
    // the writer is memory: it does not fail
    written.map_err(|e| BundleError::OutputUnwritable { path: String::new(), reason: e.to_string() })
}

/// Where the stub's own bytes end: its length, or where a payload it already carries starts, so that bundling with a
/// bundled binary does not stack a payload and a trailer on every pass. Leaves the file at its start.
fn stub_end(stub: &mut File) -> std::io::Result<u64> {
    let file_len = stub.seek(SeekFrom::End(0))?;
    let mut end = file_len;
    if let Some(trailer_start) = file_len.checked_sub(TRAILER_SIZE) {
        stub.seek(SeekFrom::Start(trailer_start))?;
        let mut trailer = [0u8; TRAILER_LEN];
        stub.read_exact(&mut trailer)?;
        // a trailer whose offset points past itself is left alone
        if let Ok(Some(TrailerHeader { offset, .. })) = parse_trailer(&trailer)
            && offset < trailer_start
        {
            end = offset;
        }
    }
    stub.seek(SeekFrom::Start(0))?;
    Ok(end)
}

/// What a version 2 executable is allowed and carries, besides its source.
#[derive(Debug, Clone, Copy)]
pub struct Allowed<'a> {
    /// The modules the script may `require`.
    pub allow: &'a [String],
    /// The native libraries it needs, extracted when it starts.
    pub natives: &'a [Native],
}

/// Writes `output`: the binary at `stub` (without a payload it may carry), `source`, the trailer; executable on Unix.
/// Everything that is read and checked (the stub's trailer, the payload's size) is done before `output` is touched;
/// then the stub's bytes are copied file to file (by the kernel on Linux, without passing through this process), and
/// the payload and trailer appended. A failure past that point (a full disk, say) can leave a partial file, as a
/// failed write always could. With `allowed` the executable is version 2 and refuses any other module; without, version 1
/// and loads any. `@neoc/compile` passes the running binary as `stub`, and so does `neoc compile`.
///
/// # Errors
/// The stub cannot be read, the payload is too large, or the output cannot be written.
pub fn pack(
    stub: &Path,
    source: &[u8],
    allowed: Option<Allowed<'_>>,
    output: &Path,
) -> Result<(), BundleError> {
    let unreadable = |e: std::io::Error| BundleError::StubUnreadable {
        reason: format!("cannot read stub {}: {e}", stub.display()),
    };
    let mut stub_file = File::open(stub).map_err(unreadable)?;
    let stub_len = stub_end(&mut stub_file).map_err(unreadable)?;
    let mut tail = Vec::new();
    match allowed {
        None => write_trailer(&mut tail, source, stub_len)?,
        Some(allowed) => {
            write_trailer_as(&mut tail, &join_header(&allowed, source)?, stub_len, TRAILER_VERSION_ALLOW)?;
        }
    }

    let unwritable =
        |reason: String| BundleError::OutputUnwritable { path: output.display().to_string(), reason };
    let mut out = if same_file(stub, &stub_file, output) {
        // bundling a binary onto itself: its bytes are already there, past them is the payload it carried
        // opened to write, not to append: Windows refuses to cut a file through a handle that may only append
        let mut out = OpenOptions::new().write(true).open(output).map_err(|e| unwritable(e.to_string()))?;
        out.set_len(stub_len).map_err(|e| unwritable(e.to_string()))?;
        out.seek(SeekFrom::End(0)).map_err(|e| unwritable(e.to_string()))?;
        out
    } else {
        let mut out = File::create(output).map_err(|e| unwritable(e.to_string()))?;
        copy_stub(&stub_file, stub_len, &mut out, stub, output)?;
        out
    };
    out.write_all(&tail).map_err(|e| unwritable(e.to_string()))?;
    set_executable(&out).map_err(|e| unwritable(format!("cannot set the executable bit: {e}")))
}

/// Copies the first `len` bytes of `stub` (read from its start) to `out`. On Linux `std::io::copy` hands a file to file
/// copy to the kernel (`copy_file_range`, which shares the blocks where the file system can), so the binary is
/// neither read into memory nor written from it; elsewhere it copies through the reader's buffer, a mebibyte at a
/// time rather than `std::io::copy`'s 8 KiB.
fn copy_stub(
    stub: &File,
    len: u64,
    out: &mut File,
    stub_path: &Path,
    output: &Path,
) -> Result<(), BundleError> {
    let mut stub = std::io::BufReader::with_capacity(COPY_CHUNK, stub.take(len));
    let copied = std::io::copy(&mut stub, out).map_err(|e| BundleError::OutputUnwritable {
        path: output.display().to_string(),
        reason: e.to_string(),
    })?;
    if copied == len {
        Ok(())
    } else {
        Err(BundleError::StubUnreadable {
            reason: format!("cannot read stub {}: it changed while it was copied", stub_path.display()),
        })
    }
}

/// Whether `output` is the file `stub` is: then it is cut and appended to, not truncated and copied onto itself.
#[cfg(unix)]
fn same_file(_stub_path: &Path, stub: &File, output: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (stub.metadata(), std::fs::metadata(output)) {
        (Ok(stub), Ok(output)) => stub.dev() == output.dev() && stub.ino() == output.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_file(stub_path: &Path, _stub: &File, output: &Path) -> bool {
    match (std::fs::canonicalize(stub_path), std::fs::canonicalize(output)) {
        (Ok(stub), Ok(output)) => stub == output,
        _ => false,
    }
}

/// [`pack`] for the source in the file `entrypoint`, with no native libraries.
///
/// # Errors
/// The entrypoint cannot be read, or see [`pack`].
pub(crate) fn bundle_with(
    stub: &Path,
    entrypoint: &Path,
    output: &Path,
    allow: Option<&[String]>,
) -> Result<(), BundleError> {
    let source = std::fs::read(entrypoint).map_err(|e| BundleError::EntrypointUnreadable {
        path: entrypoint.display().to_string(),
        reason: e.to_string(),
    })?;
    pack(stub, &source, allow.map(|allow| Allowed { allow, natives: &[] }), output)
}

/// Sets the executable bits on the open `output`. Unix only; nothing elsewhere.
#[cfg(unix)]
fn set_executable(output: &File) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = output.metadata()?.permissions();
    perms.set_mode(perms.mode() | 0o111);
    output.set_permissions(perms)
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
fn set_executable(_output: &File) -> std::io::Result<()> {
    Ok(())
}

#[mlua_ir::module("@neoc/compile")]
pub mod compile {
    use std::path::Path;

    use mlua_ir::{LuaError, Shape};
    use serde::{Deserialize, Serialize};

    use super::bundle_with;

    /// Why an executable was not built.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum BundleError {
        /// The source file cannot be read: it is not there, or not this process's to read.
        #[error("cannot read {path}: {reason}")]
        EntrypointUnreadable {
            /// The entrypoint asked for.
            path: String,
            /// What the operating system said.
            reason: String,
        },
        /// The running binary, which every bundle starts with, cannot be found or read.
        #[error("{reason}")]
        StubUnreadable {
            /// What could not be done, and what the operating system said.
            reason: String,
        },
        /// The source is larger than a bundle can hold (4 GiB).
        #[error("payload too large (>4 GiB)")]
        TooLarge,
        /// The executable cannot be written, or cannot be made executable.
        #[error("cannot write {path}: {reason}")]
        OutputUnwritable {
            /// The output asked for.
            path: String,
            /// What the operating system said.
            reason: String,
        },
    }

    /// What to bundle, and where to.
    #[derive(Debug, Clone, Serialize, Deserialize, Shape)]
    #[serde(deny_unknown_fields)]
    pub struct Bundle {
        /// The Lua source file the executable runs.
        pub entrypoint: String,
        /// The executable to write; a file already there is replaced.
        pub output: String,
    }

    /// Build a standalone executable: a copy of the running binary that runs the source at `entrypoint`. When the
    /// running script is under a permission policy (`neoc run`), the executable carries the modules granted for good (never an "allow once" answer)
    /// and refuses any other at run time.
    ///
    /// ```luau
    /// assert(compile.bundle({ entrypoint = "main.lua", output = "my-app" }))
    /// ```
    pub fn bundle(lua: &mlua::Lua, bundle: Bundle) -> Result<(), BundleError> {
        let stub = std::env::current_exe().map_err(|e| BundleError::StubUnreadable {
            reason: format!("cannot resolve current executable: {e}"),
        })?;
        // the executable carries what this script was granted, and never asks for more
        let allow = neoc_vm_core::modules::policy(lua).and_then(|policy| policy.granted());
        bundle_with(&stub, Path::new(&bundle.entrypoint), Path::new(&bundle.output), allow.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use mlua::{Lua, Value};

    use super::*;

    // --- trailer format ---

    /// `stub`, `payload` and a trailer with this magic, version, offset and length.
    #[allow(clippy::trivially_copy_pass_by_ref)] // the callers pass the `TRAILER_MAGIC` constant, a `&[u8; 7]`
    fn file_with(
        stub: &[u8],
        payload: &[u8],
        magic: &[u8; 7],
        version: u8,
        offset: u64,
        length: u32,
    ) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().expect("tempfile");
        f.write_all(stub).unwrap();
        f.write_all(payload).unwrap();
        f.write_all(magic).unwrap();
        f.write_all(&[version]).unwrap();
        f.write_all(&offset.to_le_bytes()).unwrap();
        f.write_all(&length.to_le_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    fn write_bundled(stub: &[u8], payload: &[u8]) -> tempfile::NamedTempFile {
        let length = u32::try_from(payload.len()).unwrap();
        file_with(stub, payload, TRAILER_MAGIC, TRAILER_VERSION, stub.len() as u64, length)
    }

    fn detected(f: &tempfile::NamedTempFile) -> Vec<u8> {
        detect_embedded_payload_from(f.path()).expect("no trailer error").expect("should detect payload")
    }

    #[test]
    fn trailer_roundtrip_basic() {
        let payload = b"print('hello from compiled neoc')";
        assert_eq!(detected(&write_bundled(b"fake-neoc-binary-stub", payload)), payload);
    }

    #[test]
    fn trailer_roundtrip_empty_payload() {
        assert!(detected(&write_bundled(b"stub", b"")).is_empty());
    }

    #[test]
    fn trailer_roundtrip_large_payload() {
        let stub = vec![0u8; 1024 * 1024];
        let payload: Vec<u8> = (0..65536u32).map(|i| u8::try_from(i % 251).unwrap()).collect();
        assert_eq!(detected(&write_bundled(&stub, &payload)), payload);
    }

    #[test]
    fn no_trailer_returns_none() {
        let mut f = tempfile::NamedTempFile::new().expect("tempfile");
        f.write_all(b"just a plain binary, no trailer").unwrap();
        f.flush().unwrap();
        assert!(detect_embedded_payload_from(f.path()).expect("no trailer error").is_none());
        // shorter than a trailer, and not there at all
        let mut short = tempfile::NamedTempFile::new().expect("tempfile");
        short.write_all(b"NEOC_BL").unwrap();
        short.flush().unwrap();
        assert!(detect_embedded_payload_from(short.path()).expect("no trailer error").is_none());
        let gone = short.path().with_extension("gone");
        assert!(detect_embedded_payload_from(&gone).expect("no trailer error").is_none());
    }

    #[test]
    fn wrong_magic_returns_none() {
        // seven bytes, as the magic is, so the reader inspects the right ones
        let f = file_with(b"stub-data", b"", b"BADMAGX", TRAILER_VERSION, 9, 0);
        assert!(detect_embedded_payload_from(f.path()).expect("no trailer error").is_none());
    }

    #[test]
    fn unknown_version_returns_error() {
        let f = file_with(b"fake-stub", b"irrelevant", TRAILER_MAGIC, 0xFF, 9, 10);
        assert_eq!(detect_embedded_payload_from(f.path()), Err(TrailerError::UnknownVersion(0xFF)));
    }

    #[test]
    fn corrupt_bounds_returns_error() {
        let f = file_with(b"stub", b"", TRAILER_MAGIC, TRAILER_VERSION, 9999, 100);
        assert_eq!(
            detect_embedded_payload_from(f.path()),
            Err(TrailerError::CorruptBounds { offset: 9999, length: 100, file_len: 24 })
        );
        // an offset and a length that would wrap
        let f = file_with(b"stub", b"", TRAILER_MAGIC, TRAILER_VERSION, u64::MAX, u32::MAX);
        assert!(matches!(detect_embedded_payload_from(f.path()), Err(TrailerError::CorruptBounds { .. })));
    }

    #[test]
    fn the_trailer_constants_are_the_format() {
        assert_eq!(TRAILER_MAGIC, b"NEOC_BL");
        assert_eq!(TRAILER_MAGIC.len(), 7);
        assert_eq!(TRAILER_SIZE, 20);
        assert_eq!(TRAILER_LEN as u64, TRAILER_SIZE);
        assert_eq!(TRAILER_VERSION, 0x01);
    }

    #[test]
    fn write_trailer_field_layout() {
        let stub_len: u64 = 42;
        let payload = b"hello";
        let mut buf: Vec<u8> = Vec::new();
        write_trailer(&mut buf, payload, stub_len).unwrap();

        assert_eq!(&buf[..5], b"hello");
        assert_eq!(&buf[5..12], TRAILER_MAGIC);
        assert_eq!(buf[12], TRAILER_VERSION);
        assert_eq!(u64::from_le_bytes(buf[13..21].try_into().unwrap()), stub_len);
        assert_eq!(u32::from_le_bytes(buf[21..25].try_into().unwrap()), 5);
        assert_eq!(buf.len(), 25);
    }

    // --- bundling ---

    /// A bundle is the stub, the source and the trailer, and the binary finds the source in it.
    #[test]
    fn a_bundle_is_the_stub_and_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let (stub, entry, output) =
            (dir.path().join("stub"), dir.path().join("main.lua"), dir.path().join("app"));
        std::fs::write(&stub, b"fake-neoc-binary").unwrap();
        std::fs::write(&entry, b"print('bundled')").unwrap();
        bundle_with(&stub, &entry, &output, None).unwrap();

        let written = std::fs::read(&output).unwrap();
        assert_eq!(written.len(), b"fake-neoc-binary".len() + b"print('bundled')".len() + TRAILER_LEN);
        assert!(written.starts_with(b"fake-neoc-binary"));
        assert_eq!(detect_embedded_payload_from(&output).unwrap().unwrap(), b"print('bundled')");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&output).unwrap().permissions().mode() & 0o111, 0o111);
        }
    }

    /// Bundling with a binary that is itself a bundle replaces its payload: the output is the stub, the second
    /// source and one trailer, not both payloads stacked.
    #[test]
    fn rebundle_does_not_inflate_stub() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("stub"), b"fake-neoc-binary").unwrap();
        std::fs::write(path("a.lua"), b"first-script").unwrap();
        std::fs::write(path("b.lua"), b"second-script").unwrap();
        bundle_with(&path("stub"), &path("a.lua"), &path("first"), None).unwrap();
        bundle_with(&path("first"), &path("b.lua"), &path("second"), None).unwrap();

        let second = std::fs::read(path("second")).unwrap();
        assert_eq!(second.len(), b"fake-neoc-binary".len() + b"second-script".len() + TRAILER_LEN);
        assert_eq!(detect_embedded_payload_from(&path("second")).unwrap().unwrap(), b"second-script");
        // and a trailer whose offset points past itself is left alone
        let mut odd = b"stub".to_vec();
        odd.extend_from_slice(TRAILER_MAGIC);
        odd.push(TRAILER_VERSION);
        odd.extend_from_slice(&9999u64.to_le_bytes());
        odd.extend_from_slice(&0u32.to_le_bytes());
        std::fs::write(path("odd"), &odd).unwrap();
        let mut file = File::open(path("odd")).unwrap();
        assert_eq!(stub_end(&mut file).unwrap(), odd.len() as u64);
        assert_eq!(file.stream_position().unwrap(), 0, "the stub is left at its start");
        // a stub shorter than a trailer is all stub
        std::fs::write(path("tiny"), b"tiny").unwrap();
        assert_eq!(stub_end(&mut File::open(path("tiny")).unwrap()).unwrap(), 4);
    }

    /// Bundling a binary onto itself cuts the payload it carried and appends the new one, rather than truncating the
    /// stub before it is copied.
    #[test]
    fn a_binary_bundled_onto_itself_keeps_its_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("stub"), b"fake-neoc-binary").unwrap();
        std::fs::write(path("a.lua"), b"first-script").unwrap();
        std::fs::write(path("b.lua"), b"second").unwrap();
        bundle_with(&path("stub"), &path("a.lua"), &path("app"), None).unwrap();
        bundle_with(&path("app"), &path("b.lua"), &path("app"), None).unwrap();

        let app = std::fs::read(path("app")).unwrap();
        assert_eq!(app.len(), b"fake-neoc-binary".len() + b"second".len() + TRAILER_LEN);
        assert!(app.starts_with(b"fake-neoc-binary"));
        assert_eq!(detect_embedded_payload_from(&path("app")).unwrap().unwrap(), b"second");
        // and a plain binary onto itself is the binary and the payload
        bundle_with(&path("stub"), &path("b.lua"), &path("stub"), None).unwrap();
        assert_eq!(detect_embedded_payload_from(&path("stub")).unwrap().unwrap(), b"second");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(path("stub")).unwrap().permissions().mode() & 0o111, 0o111);
        }
    }

    /// A stub that is shorter than it was when its length was taken has changed: that is an unreadable stub, not a
    /// short executable.
    #[test]
    fn a_stub_that_shrinks_while_it_is_copied_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("stub"), b"stub").unwrap();
        let stub = File::open(path("stub")).unwrap();
        let mut out = File::create(path("out")).unwrap();
        let failure = copy_stub(&stub, 99, &mut out, &path("stub"), &path("out")).unwrap_err();
        assert!(
            matches!(&failure, BundleError::StubUnreadable { reason } if reason.contains("changed while it was copied")),
            "{failure:?}"
        );
    }

    /// An output that takes no bytes (`/dev/full`) is unwritable, with the output's path.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_output_that_takes_no_bytes_is_unwritable() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("stub"), b"stub").unwrap();
        std::fs::write(path("main.lua"), b"return 1").unwrap();
        let full = Path::new("/dev/full");
        let failure = bundle_with(&path("stub"), &path("main.lua"), full, None).unwrap_err();
        assert!(
            matches!(&failure, BundleError::OutputUnwritable { path, .. } if path == "/dev/full"),
            "{failure:?}"
        );
    }

    /// An executable built under a policy carries its allowlist and the source; one built without keeps the old
    /// format, which reads back with no list.
    #[test]
    fn a_bundle_carries_its_allowlist_and_an_old_one_has_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("stub"), b"stub").unwrap();
        std::fs::write(path("main.lua"), b"print('x')").unwrap();
        let allow = vec!["@neoc/json".to_owned(), "@neoc/fs".to_owned()];
        bundle_with(&path("stub"), &path("main.lua"), &path("v2"), Some(&allow)).unwrap();
        bundle_with(&path("stub"), &path("main.lua"), &path("v1"), None).unwrap();

        let v2 = detect_embedded_from(&path("v2")).unwrap().unwrap();
        assert_eq!(v2, Embedded { source: b"print('x')".to_vec(), allow: Some(allow), natives: Vec::new() });
        assert_eq!(detect_embedded_payload_from(&path("v2")).unwrap().unwrap(), b"print('x')");
        let v1 = detect_embedded_from(&path("v1")).unwrap().unwrap();
        assert_eq!(v1, Embedded { source: b"print('x')".to_vec(), allow: None, natives: Vec::new() });
        // rebundling a version 2 executable replaces its payload too
        bundle_with(&path("v2"), &path("main.lua"), &path("again"), None).unwrap();
        assert_eq!(detect_embedded_from(&path("again")).unwrap().unwrap().allow, None);
    }

    /// The libraries follow the source, in the order the header lists them, and come back whole.
    #[test]
    fn a_bundle_carries_its_native_libraries() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("stub"), b"stub").unwrap();
        let allow = vec!["my_lib".to_owned()];
        let natives = vec![
            Native { file: "libmy_lib.so".to_owned(), bytes: vec![0, 1, 2, 3] },
            Native { file: "libother.so".to_owned(), bytes: Vec::new() },
        ];
        pack(&path("stub"), b"print('x')", Some(Allowed { allow: &allow, natives: &natives }), &path("exe"))
            .unwrap();
        let carried = detect_embedded_from(&path("exe")).unwrap().unwrap();
        assert_eq!(carried, Embedded { source: b"print('x')".to_vec(), allow: Some(allow), natives });
    }

    #[test]
    fn a_cut_header_is_corrupt() {
        let f = file_with(b"stub", b"\x09\x00\x00\x00[", TRAILER_MAGIC, TRAILER_VERSION_ALLOW, 4, 5);
        assert_eq!(detect_embedded_from(f.path()), Err(TrailerError::CorruptHeader));
        // a header that lists more library than the payload holds
        let header = br#"{"allow":[],"natives":[{"file":"a.so","len":99}]}"#;
        let mut payload = u32::try_from(header.len()).unwrap().to_le_bytes().to_vec();
        payload.extend_from_slice(header);
        let f = file_with(
            b"stub",
            &payload,
            TRAILER_MAGIC,
            TRAILER_VERSION_ALLOW,
            4,
            u32::try_from(payload.len()).unwrap(),
        );
        assert_eq!(detect_embedded_from(f.path()), Err(TrailerError::CorruptHeader));
    }

    #[test]
    fn what_cannot_be_read_or_written_is_a_typed_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("stub"), b"stub").unwrap();
        std::fs::write(path("main.lua"), b"return 1").unwrap();
        let missing = bundle_with(&path("stub"), &path("nope.lua"), &path("out"), None).unwrap_err();
        assert!(
            matches!(&missing, BundleError::EntrypointUnreadable { path, .. } if path.ends_with("nope.lua"))
        );
        assert!(!path("out").exists(), "nothing is written when the bundle fails");
        let stub = bundle_with(&path("no-stub"), &path("main.lua"), &path("out"), None).unwrap_err();
        assert!(
            matches!(&stub, BundleError::StubUnreadable { reason } if reason.contains("no-stub")),
            "{stub:?}"
        );
        let output =
            bundle_with(&path("stub"), &path("main.lua"), &path("no-dir").join("out"), None).unwrap_err();
        assert!(
            matches!(&output, BundleError::OutputUnwritable { path, .. } if path.ends_with("out")),
            "{output:?}"
        );
    }

    // --- Lua API ---

    fn engine() -> Lua {
        let lua = neoc_vm_core::make_engine().expect("engine");
        let m: mlua::Table = lua.load(r#"return require("@neoc/compile")"#).eval().unwrap();
        lua.globals().set("compile", m).unwrap();
        lua
    }

    #[test]
    fn bundle_missing_entrypoint_returns_err() {
        let lua = engine();
        let (value, kind, path, text): (Value, String, String, String) = lua
            .load(
                r#"local value, err = compile.bundle({ entrypoint = "/nonexistent.lua", output = "/tmp/nope" })
                   return value, err.kind, err.path, tostring(err)"#,
            )
            .eval()
            .unwrap();
        assert!(value.is_nil());
        assert_eq!((kind.as_str(), path.as_str()), ("entrypoint_unreadable", "/nonexistent.lua"));
        assert!(
            text.starts_with("@neoc/compile.bundle: entrypoint_unreadable: cannot read /nonexistent.lua: "),
            "{text}"
        );
    }

    #[test]
    fn bundle_requires_its_fields_and_no_others() {
        let lua = engine();
        for bundle in [
            r#"{ output = "/tmp/nope" }"#,
            r#"{ entrypoint = "main.lua" }"#,
            r#"{ entrypoint = "main.lua", output = 5 }"#,
            r#"{ entrypoint = "main.lua", output = "out", minify = true }"#,
            r#""main.lua""#,
            "nil",
        ] {
            let err = lua.load(format!("return compile.bundle({bundle})")).eval::<Value>().expect_err(bundle);
            assert!(
                err.to_string().contains("@neoc/compile.bundle: argument #1 'bundle'"),
                "{bundle}: {err}"
            );
        }
    }

    /// The module builds executables out of any file it is pointed at: an embedder leaves it out of what it
    /// offers, and then neither the script nor a module it can reach has it.
    #[test]
    fn an_embedder_can_leave_it_out() {
        let lua = neoc_vm_core::make_bare_engine().expect("engine");
        let allowed: Vec<&str> =
            neoc_vm_core::modules::names().filter(|name| *name != "@neoc/compile").collect();
        neoc_vm_core::package::install(&lua, &neoc_vm_core::PackageConfig::default().allowing(&allowed))
            .expect("install");
        let err =
            lua.load(r#"return require("@neoc/compile")"#).eval::<Value>().expect_err("refused").to_string();
        assert!(err.contains(r#"unknown module "@neoc/compile""#), "{err}");
    }
}

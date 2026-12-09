//! The sealed app, `<name>-<version>-<target>.app.ntar`: the one implementation `neoc` and `NeoCloud` share
//! ([decision 041](../../neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md), design 009).
//!
//! An `.app.ntar` is an uncompressed tar (optionally gzip-compressed; `.zst` is reserved) of an app's files and one
//! label, `ntar.json`. The format is canonical: entries are regular files in byte order of their path, with a fixed
//! time, owner and mode, so the same inputs give the same bytes ([`seal`]) and an archive that is anything else is
//! refused ([`App::from_bytes`]). Nothing here knows an application: a project builder (the CLI) hands [`seal`] the files it
//! has already resolved, and a runtime (`neoc run`, a `NeoCloud` node) hands [`Host::admit`] what it is.
//!
//! One validation contract serves both directions, so a file refused when an app is written is refused when it is read:
//!
//! - **Paths** are confined to the archive ([`path::clean`]): relative, `/`-separated, never `..`, nothing a Windows
//!   host cannot unpack, no two that differ only in case, none that is both a file and a folder.
//! - **Content** is hashed: the label's `files` names every file but `ntar.json` with its sha256, and reading checks it.
//! - **Native libraries** (found by extension or by their binary header, whatever they are called) must be the target's
//!   format and architecture, carry the ABI the label names, and, on Linux, link only the target's system base
//!   ([`native_problem`]). `windows_x64` takes none (decision 009).
//! - **A host** ([`Host`]) refuses an app built for another target or ABI, or that requires a built-in module it does
//!   not provide, naming the cause, before any of the app's code runs.
//!
//! The limits are the crate's ([`MAX_ARCHIVE`](crate::MAX_ARCHIVE), [`MAX_FILES`](crate::MAX_FILES),
//! [`MAX_ENTRIES`](crate::MAX_ENTRIES), [`MAX_PATH`](crate::MAX_PATH)).

mod admit;
#[cfg(test)]
mod fixtures;
mod label;
mod open;
pub mod path;
mod requires;
mod seal;
mod target;

pub use admit::{Catalog, Host, Kind, Provider, require_app, require_lib};
pub use label::{
    BUILTIN_FAMILIES, FORMAT, LABEL, Label, MAX_REPORTED_COMPUTED, Requires, builtins_of, canonical,
    owner_of, requires_of,
};
pub use open::App;
pub use seal::{AppSpec, Compression, NativeInput, Sealed, seal};
pub use target::{Target, abi_in, looks_native, native_problem};

use std::fmt;

/// Why an `.app.ntar` could not be written or read.
#[derive(Debug, thiserror::Error)]
pub enum NtarError {
    /// What was given is not a valid app or archive: a bad path, a broken or non-canonical tar, a label that disagrees
    /// with the files.
    #[error("{0}")]
    Malformed(String),
    /// The app is well formed but may not be written or run: each problem names the package and the target.
    #[error("{0}")]
    Refused(#[from] Refusal),
}

impl NtarError {
    pub(crate) fn malformed(message: impl Into<String>) -> Self {
        Self::Malformed(message.into())
    }
}

/// The reasons an app is refused, one plain message each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The messages, at least one.
    pub problems: Vec<String>,
}

impl Refusal {
    pub(crate) fn of(problems: Vec<String>) -> Result<(), Self> {
        if problems.is_empty() { Ok(()) } else { Err(Self { problems }) }
    }
}

impl fmt::Display for Refusal {
    /// One problem is the whole message; several are a list.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.problems.as_slice() {
            [one] => f.write_str(one),
            many => {
                for (i, problem) in many.iter().enumerate() {
                    if i > 0 {
                        f.write_str("\n")?;
                    }
                    write!(f, "  - {problem}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// A lowercase hexadecimal sha256.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;
    Sha256::digest(bytes).iter().fold(String::with_capacity(64), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

#[cfg(test)]
mod tests;

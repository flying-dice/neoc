//! Reads the versions of the Luau sources and of mlua out of the workspace's `Cargo.lock`, so the ABI string is the
//! versions actually built and cannot drift from them.

use std::{env, fs, path::PathBuf};

/// The version of the package `name` in a `Cargo.lock`, without the `+build` metadata.
fn locked_version(lock: &str, name: &str) -> Option<String> {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == format!("name = \"{name}\"") {
            let version = lines.next()?.trim().strip_prefix("version = \"")?.strip_suffix('"')?;
            return Some(version.to_owned());
        }
    }
    None
}

/// The version of the interface between host and module: the symbol names and the entry point's contract. Bump it
/// when either changes.
const INTERFACE: u32 = 1;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let lock_path = manifest.join("../../Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock_path.display());
    let lock = fs::read_to_string(&lock_path).unwrap_or_default();
    // `0.22.0+luau740`: the part after `+` is the Luau release the sources are of
    let luau = locked_version(&lock, "luau0-src")
        .and_then(|v| v.split_once("+luau").map(|(_, release)| release.to_owned()))
        .unwrap_or_else(|| "unknown".to_owned());
    let mlua = locked_version(&lock, "mlua").unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=NEOC_MLUA={mlua}");
    println!("cargo:rustc-env=NEOC_ABI=neoc-module/{INTERFACE} luau/{luau} mlua/{mlua}");
}

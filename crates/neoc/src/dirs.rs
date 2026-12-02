//! Where neoc keeps what belongs to the person and not to a project: the cache and the trust store, under the
//! folders the XDG convention names (`$XDG_CACHE_HOME`, `$XDG_CONFIG_HOME`), else `~/.cache` and `~/.config`.

use std::path::PathBuf;

/// `$<xdg>/neoc/<sub>`, else `~/<fallback>/neoc/<sub>`.
fn user_dir(xdg: &str, fallback: &str, sub: &str) -> Result<PathBuf, String> {
    let base = std::env::var_os(xdg)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(fallback)))
        .ok_or_else(|| format!("cannot tell where to keep neoc's files: set HOME or {xdg}"))?;
    Ok(base.join("neoc").join(sub))
}

/// Where native libraries from packages and executables are extracted: one folder per library, named for its hash.
pub fn native_cache() -> Result<PathBuf, String> {
    user_dir("XDG_CACHE_HOME", ".cache", "native")
}

/// Where the answers given about an archive are kept: one `<sha256>.json` per archive.
pub fn trust_store() -> Result<PathBuf, String> {
    user_dir("XDG_CONFIG_HOME", ".config", "trust")
}

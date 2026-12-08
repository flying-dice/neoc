//! Where neoc keeps what belongs to the person and not to a project: the cache and the trust store, under the
//! folders the XDG convention names (`$XDG_CACHE_HOME`, `$XDG_CONFIG_HOME`), else `~/.cache` and `~/.config`, else on Windows `%LOCALAPPDATA%` and `%APPDATA%`.

use std::path::PathBuf;

/// `$<xdg>/neoc/<sub>`, else `~/<fallback>/neoc/<sub>`, else (on Windows, where a stock session has no `HOME`) the
/// per-user data folder Windows names: `%LOCALAPPDATA%` for what is cache, `%APPDATA%` for configuration.
fn user_dir(xdg: &str, fallback: &str, windows: &str, sub: &str) -> Result<PathBuf, String> {
    resolve(&|name| std::env::var_os(name), xdg, fallback, windows, sub)
}

/// [`user_dir`] over any lookup of environment variables.
fn resolve(
    get: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    xdg: &str,
    fallback: &str,
    windows: &str,
    sub: &str,
) -> Result<PathBuf, String> {
    let set = |name: &str| {
        get(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let base = set(xdg)
        .or_else(|| set("HOME").map(|home| home.join(fallback)))
        .or_else(|| cfg!(windows).then(|| set(windows)).flatten())
        .ok_or_else(|| format!("cannot tell where to keep neoc's files: set HOME or {xdg}"))?;
    Ok(base.join("neoc").join(sub))
}

/// Where native libraries from packages and executables are extracted: one folder per library, named for its hash.
pub fn native_cache() -> Result<PathBuf, String> {
    user_dir("XDG_CACHE_HOME", ".cache", "LOCALAPPDATA", "native")
}

/// Where the answers given about an archive are kept: one `<sha256>.json` per archive.
pub fn trust_store() -> Result<PathBuf, String> {
    user_dir("XDG_CONFIG_HOME", ".config", "APPDATA", "trust")
}

/// Where a sealed app (an `.app.ntar`) is unpacked, once: one folder per app, named for the sha256 of its tar.
pub fn app_cache() -> Result<PathBuf, String> {
    user_dir("XDG_CACHE_HOME", ".cache", "LOCALAPPDATA", "apps")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into())
        }
    }

    #[test]
    fn xdg_wins_then_home_and_an_empty_value_is_unset() {
        let at = |pairs: &[(&str, &str)]| {
            resolve(
                &env(pairs),
                "XDG_CACHE_HOME",
                ".cache",
                "LOCALAPPDATA",
                "apps",
            )
        };
        assert_eq!(
            at(&[("XDG_CACHE_HOME", "/x"), ("HOME", "/h")]).unwrap(),
            PathBuf::from("/x/neoc/apps")
        );
        assert_eq!(
            at(&[("HOME", "/h")]).unwrap(),
            PathBuf::from("/h/.cache/neoc/apps")
        );
        assert_eq!(
            at(&[("XDG_CACHE_HOME", ""), ("HOME", "/h")]).unwrap(),
            PathBuf::from("/h/.cache/neoc/apps")
        );
    }

    #[test]
    fn a_stock_windows_session_uses_the_per_user_data_folder_and_elsewhere_there_is_none() {
        let at = |pairs: &[(&str, &str)]| {
            resolve(
                &env(pairs),
                "XDG_CACHE_HOME",
                ".cache",
                "LOCALAPPDATA",
                "apps",
            )
        };
        let found = at(&[("LOCALAPPDATA", "C:/Users/a/AppData/Local")]);
        if cfg!(windows) {
            assert_eq!(
                found.unwrap(),
                PathBuf::from("C:/Users/a/AppData/Local/neoc/apps")
            );
        } else {
            assert!(found.unwrap_err().contains("set HOME or XDG_CACHE_HOME"));
        }
        assert!(at(&[]).is_err());
    }
}

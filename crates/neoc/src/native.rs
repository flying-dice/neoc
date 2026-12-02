//! Native libraries that arrive inside something: a package (`neoc run app.zip`) or a compiled executable. A library
//! cannot be loaded from memory, so each is written to a folder named for its SHA-256 under
//! [`dirs::native_cache`] (a changed library is a new file, never one overwritten), and the cpath templates that reach
//! it are put first on `package.cpath`. `neoc-native` then loads it, ABI check included, as it loads any library.

use std::path::Path;

use neoc_vm::resolve::{DEFAULT_CPATH, templates};
use sha2::{Digest, Sha256};

use crate::dirs;

/// The file extension this platform's libraries have, if `file` has it: the extensions the default cpath names.
fn extension_of(file: &str) -> Option<&'static str> {
    templates(DEFAULT_CPATH)
        .filter_map(|template| template.rsplit_once("?."))
        .map(|(_, extension)| extension)
        .find(|extension| file.ends_with(&format!(".{extension}")))
}

/// Writes `bytes` as `name` in `dir`, beside and renamed, so a library another run is opening is never half there.
fn write_once(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let file = dir.join(name);
    if file.is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let partial = dir.join(format!("{name}.{}.partial", std::process::id()));
    std::fs::write(&partial, bytes)
        .and_then(|()| std::fs::rename(&partial, &file))
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// Extracts the libraries for this platform among `libraries` (`(path or file name, bytes)`; others are skipped) and
/// returns the cpath templates that reach them. A file named `lib<name>.<ext>`, as cargo makes it, is reached as the
/// module `<name>` too.
///
/// # Errors
/// The cache folder cannot be found or written.
pub fn extract<'a>(libraries: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Result<Vec<String>, String> {
    let cache = dirs::native_cache()?;
    let mut templates = Vec::new();
    for (path, bytes) in libraries {
        let Some(extension) = extension_of(path) else { continue };
        let name = path.rsplit('/').next().unwrap_or(path);
        let dir = cache.join(format!("{:x}", Sha256::digest(bytes)));
        write_once(&dir, name, bytes)?;
        templates.push(format!("{}/?.{extension}", dir.display()));
        if name.starts_with("lib") {
            templates.push(format!("{}/lib?.{extension}", dir.display()));
        }
    }
    Ok(templates)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_platforms_libraries_are_extracted() {
        assert_eq!(extract([("main.luau", b"x".as_slice()), ("a.dll", b"x".as_slice())]).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_library_is_written_whole_and_only_once() {
        assert_eq!(extension_of("x.exe"), None);
        let dir = tempfile::tempdir().unwrap();
        write_once(dir.path(), "libx.so", b"abc").unwrap();
        write_once(dir.path(), "libx.so", b"never written").unwrap();
        assert_eq!(std::fs::read(dir.path().join("libx.so")).unwrap(), b"abc");
    }
}

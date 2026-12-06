//! Native libraries that arrive inside something: a package (`neoc run app.zip`) or a compiled executable. A library
//! cannot be loaded from memory, so each is written to a folder named for its SHA-256 under
//! [`dirs::native_cache`] (a changed library is a new file, never one overwritten), and the cpath templates that reach
//! it are put first on `package.cpath`. `neoc-native` then loads it, ABI check included, as it loads any library.

use std::io::{ErrorKind, Write};
use std::path::Path;

use neoc_vm::resolve::{DEFAULT_CPATH, templates};
use sha2::{Digest, Sha256};

use crate::dirs;

/// The SHA-256 of `bytes` in lower-case hex: the names of the native cache's folders and of the trust store's files.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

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
    let error = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut builder = tempfile::Builder::new();
    builder.prefix(".neoc-native-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o666)); // filtered by the caller's umask
    }
    let mut partial = builder.tempfile_in(dir).map_err(error)?;
    partial.write_all(bytes).map_err(error)?;
    match partial.persist_noclobber(&file) {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == ErrorKind::AlreadyExists && file.is_file() => Ok(()),
        Err(e) => Err(error(e.error)),
    }
}

/// Extracts the libraries for this platform among `libraries` (`(path or file name, bytes)`; others are skipped) and
/// returns the cpath templates that reach them. A file named `lib<name>.<ext>`, as cargo makes it, is reached as the
/// module `<name>` too.
///
/// # Errors
/// There is a library to extract and the cache folder cannot be found or written. With none, nothing is looked up.
pub fn extract<'a>(
    libraries: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Result<Vec<String>, String> {
    extract_into(dirs::native_cache, libraries)
}

/// [`extract`] into the folder `cache` names, which is asked for only when there is a library to write.
fn extract_into<'a>(
    cache: impl FnOnce() -> Result<std::path::PathBuf, String>,
    libraries: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Result<Vec<String>, String> {
    let libraries: Vec<_> = libraries
        .into_iter()
        .filter_map(|(path, bytes)| Some((path, bytes, extension_of(path)?)))
        .collect();
    if libraries.is_empty() {
        return Ok(Vec::new());
    }
    let cache = cache()?;
    let mut templates = Vec::new();
    for (path, bytes, extension) in libraries {
        let name = path.rsplit('/').next().unwrap_or(path);
        let dir = cache.join(sha256_hex(bytes));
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

    /// The names already on disk (cache folders, trust files) were written as `{:x}` of the digest: the same text.
    #[test]
    fn sha256_hex_is_the_lower_case_digest() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn only_this_platforms_libraries_are_extracted() {
        let foreign = if cfg!(windows) { "a.so" } else { "a.dll" };
        assert_eq!(
            extract([("main.luau", b"x".as_slice()), (foreign, b"x".as_slice())]).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn nothing_to_extract_needs_no_cache_folder() {
        let no_home = || Err("cannot tell where to keep neoc's files".to_owned());
        assert_eq!(
            extract_into(no_home, [("main.luau", b"x".as_slice())]).unwrap(),
            Vec::<String>::new()
        );
        let (name, bytes) = (
            format!(
                "x.{}",
                extension_of("x.so")
                    .or(extension_of("x.dylib"))
                    .or(extension_of("x.dll"))
                    .unwrap()
            ),
            b"x".as_slice(),
        );
        assert!(
            extract_into(no_home, [(name.as_str(), bytes)])
                .unwrap_err()
                .contains("cannot tell where")
        );
    }

    #[test]
    fn concurrent_writers_publish_one_complete_library() {
        let directory = tempfile::tempdir().unwrap();
        let gate = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for byte in 0..8 {
                let directory = directory.path();
                let gate = &gate;
                scope.spawn(move || {
                    let payload = vec![byte; 65536];
                    gate.wait();
                    write_once(directory, "fixture.so", &payload).unwrap();
                    let cached = std::fs::read(directory.join("fixture.so")).unwrap();
                    assert_eq!(cached.len(), payload.len());
                    assert!(cached.iter().all(|value| *value == cached[0]));
                });
            }
        });
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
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

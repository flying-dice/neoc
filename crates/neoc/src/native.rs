//! Native libraries that arrive inside something: a package (`neoc run app.zip`) or a compiled executable. A library
//! cannot be loaded from memory, so each is written to a folder named for its SHA-256 under
//! [`dirs::native_cache`] (a changed library is a new file, never one overwritten), and the cpath templates that reach
//! it are put first on `package.cpath`. A compiled executable's library is also a module of require-by-string at its
//! path in the app ([`CarriedSource`]): an alias or a relative path the app wrote reaches the extracted file. (A
//! package reaches its libraries only through `package.cpath`: decision 041 makes the `.app.ntar` the only archive
//! that carries native libraries.) `neoc-native` then loads a library, ABI check included, as it loads any library.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::sync::Arc;

use neoc_vm::resolve::{
    DEFAULT_CPATH, ModuleSource, PathStyle, is_folder_of, normalize, templates,
};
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

/// The libraries a package or an executable carries, once extracted.
#[derive(Debug, Default)]
pub struct Extracted {
    /// The cpath templates that reach them by name.
    pub templates: Vec<String>,
    /// Each library's path in the package (normalised), and the file it was extracted to.
    pub files: BTreeMap<String, String>,
}

/// Extracts the libraries for this platform among `libraries` (`(path in the package, bytes)`; others are skipped).
/// Each is reached at its own path by require-by-string ([`CarriedSource`]), and by name through the cpath
/// templates returned: a file named `lib<name>.<ext>`, as cargo makes it, is reached as the module `<name>` too.
///
/// # Errors
/// There is a library to extract and the cache folder cannot be found or written. With none, nothing is looked up.
pub fn extract<'a>(
    libraries: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Result<Extracted, String> {
    extract_into(dirs::native_cache, libraries)
}

/// [`extract`] into the folder `cache` names, which is asked for only when there is a library to write.
fn extract_into<'a>(
    cache: impl FnOnce() -> Result<std::path::PathBuf, String>,
    libraries: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Result<Extracted, String> {
    let libraries: Vec<_> = libraries
        .into_iter()
        .filter_map(|(path, bytes)| Some((path, bytes, extension_of(path)?)))
        .collect();
    if libraries.is_empty() {
        return Ok(Extracted::default());
    }
    let cache = cache()?;
    let mut extracted = Extracted::default();
    for (path, bytes, extension) in libraries {
        let name = path.rsplit('/').next().unwrap_or(path);
        let dir = cache.join(sha256_hex(bytes));
        write_once(&dir, name, bytes)?;
        extracted
            .templates
            .push(format!("{}/?.{extension}", dir.display()));
        if name.starts_with("lib") {
            extracted
                .templates
                .push(format!("{}/lib?.{extension}", dir.display()));
        }
        extracted.files.insert(
            normalize(path),
            dir.join(name).to_string_lossy().into_owned(),
        );
    }
    Ok(extracted)
}

/// Whether `path` (normalised) is one of Luau's configuration files, `.luaurc` or `.config.luau`, in any folder.
pub(crate) fn is_luau_config(path: &str) -> bool {
    matches!(path.rsplit('/').next(), Some(".luaurc" | ".config.luau"))
}

/// A compiled executable's files as require-by-string reads them (`inner`, the file system it runs in), with the native
/// libraries it carries reachable at their paths in the app: `require("./native/my_lib")`, or an alias to it in the
/// app's `.luaurc`, opens the file the library was extracted to. `files` are what a compiled executable
/// carries besides its bundle, its configuration files: once it carries them, they are the only `.luaurc` and
/// `.config.luau` read, so one where it runs cannot change where a shipped alias leads. Any other file is `inner`'s.
pub struct CarriedSource {
    files: Option<BTreeMap<String, Vec<u8>>>,
    inner: Arc<dyn ModuleSource>,
    libraries: BTreeMap<String, String>,
}

impl CarriedSource {
    /// `inner`'s files, with `libraries` (a library's path in the package, and the file it was extracted to).
    pub fn new(inner: Arc<dyn ModuleSource>, libraries: BTreeMap<String, String>) -> Self {
        Self {
            files: None,
            inner,
            libraries,
        }
    }

    /// The same, carrying `files` (by path, normalised here): the only configuration files it reads, and read before
    /// `inner`'s.
    #[must_use]
    pub fn with_files(mut self, files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        self.files = Some(
            files
                .into_iter()
                .map(|(path, bytes)| (normalize(&path), bytes))
                .collect(),
        );
        self
    }

    /// Where `path` is read from: a carried file's bytes, `None` for `inner`, or `Err` for a configuration file that
    /// is not carried when configuration is carried, which is then not there.
    fn carried(&self, path: &str) -> Result<Option<&Vec<u8>>, ()> {
        let Some(files) = &self.files else {
            return Ok(None);
        };
        let path = normalize(path);
        match files.get(&path) {
            Some(bytes) => Ok(Some(bytes)),
            None if is_luau_config(&path) => Err(()),
            None => Ok(None),
        }
    }
}

impl ModuleSource for CarriedSource {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        match self.carried(path) {
            Ok(Some(bytes)) => Some(bytes.clone()),
            Ok(None) => self.inner.read(path),
            Err(()) => None,
        }
    }

    fn exists(&self, path: &str) -> bool {
        match self.carried(path) {
            Ok(Some(_)) => true,
            Ok(None) => self.inner.exists(path),
            Err(()) => false,
        }
    }

    fn read_or_why(&self, path: &str) -> Result<Vec<u8>, String> {
        match self.carried(path) {
            Ok(Some(bytes)) => Ok(bytes.clone()),
            Ok(None) => self.inner.read_or_why(path),
            Err(()) => Err(format!(
                "{path}: the executable carries no such configuration file"
            )),
        }
    }

    fn is_dir(&self, path: &str) -> bool {
        self.files
            .as_ref()
            .is_some_and(|files| is_folder_of(files.keys(), path))
            || is_folder_of(self.libraries.keys(), path)
            || self.inner.is_dir(path)
    }

    fn library_file(&self, path: &str) -> Option<String> {
        match self.libraries.get(&normalize(path)) {
            Some(file) => Some(file.clone()),
            // carrying no configuration, the source is one that finds its libraries itself: an executable built
            // before it carried files (or by a script) finds a library where it runs, through the file system's own
            // source, as it did; a package's own files hold none, so nothing outside it is reached
            None if self.files.is_none() => self.inner.library_file(path),
            None => None,
        }
    }

    fn path_style(&self) -> PathStyle {
        self.inner.path_style()
    }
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
        let extracted =
            extract([("main.luau", b"x".as_slice()), (foreign, b"x".as_slice())]).unwrap();
        assert!(extracted.templates.is_empty() && extracted.files.is_empty());
    }

    #[test]
    fn nothing_to_extract_needs_no_cache_folder() {
        let no_home = || Err("cannot tell where to keep neoc's files".to_owned());
        let extracted = extract_into(no_home, [("main.luau", b"x".as_slice())]).unwrap();
        assert!(extracted.templates.is_empty() && extracted.files.is_empty());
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
    fn a_carried_library_is_reached_at_its_path_in_the_package_and_nothing_else_is() {
        let cache = tempfile::tempdir().unwrap();
        let library = format!("native/libmy_lib.{}", neoc_vm::resolve::NATIVE_EXTENSION);
        let extracted = extract_into(
            || Ok(cache.path().to_owned()),
            [(library.as_str(), b"abc".as_slice())],
        )
        .unwrap();
        let opened = extracted.files.get(&library).unwrap().clone();
        assert_eq!(std::fs::read(&opened).unwrap(), b"abc");
        assert_eq!(extracted.templates.len(), 2);
        let package =
            neoc_vm::resolve::MemorySource::new([("main.luau".to_owned(), b"return 1".to_vec())]);
        let source = CarriedSource::new(Arc::new(package), extracted.files)
            .with_files([("./.luaurc".to_owned(), b"{}".to_vec())]);
        assert_eq!(
            source.library_file(&format!("./{library}")).as_deref(),
            Some(opened.as_str())
        );
        // a library the package does not carry is not one, even where a file of that name is on disk
        assert_eq!(source.library_file(&opened), None);
        assert_eq!(source.read(".luaurc").as_deref(), Some(b"{}".as_slice()));
        assert_eq!(source.read_or_why(".luaurc").unwrap(), b"{}");
        assert!(source.exists(".luaurc") && source.exists("main.luau"));
        assert_eq!(source.read_or_why("main.luau").unwrap(), b"return 1");
        assert_eq!(
            source.read("main.luau").as_deref(),
            Some(b"return 1".as_slice())
        );
        assert!(source.is_dir("native") && source.is_dir("") && !source.is_dir("other"));
        assert_eq!(source.path_style(), PathStyle::Posix);
    }

    /// Where an executable runs, a `.luaurc` of its own (here `inner`'s) cannot change where a shipped alias leads:
    /// once configuration is carried, only the carried files are read, and one not carried is not there. Built before
    /// there were carried files, it reads them where it runs, as it always did.
    #[test]
    fn carried_configuration_is_the_only_configuration_and_none_carried_reads_where_it_runs() {
        let here = || {
            Arc::new(neoc_vm::resolve::MemorySource::new([
                (
                    ".luaurc".to_owned(),
                    br#"{"aliases":{"x":"./elsewhere"}}"#.to_vec(),
                ),
                ("lib/.config.luau".to_owned(), b"return {}".to_vec()),
                ("lib/a.luau".to_owned(), b"return 1".to_vec()),
            ]))
        };
        let shipped = br#"{"aliases":{"x":"./native/x"}}"#.to_vec();
        let carried = CarriedSource::new(here(), BTreeMap::new())
            .with_files([(".luaurc".to_owned(), shipped.clone())]);
        assert_eq!(carried.read(".luaurc"), Some(shipped.clone()));
        assert_eq!(carried.read("lib/.config.luau"), None);
        assert!(!carried.exists("lib/.config.luau"));
        assert!(
            carried
                .read_or_why("lib/.config.luau")
                .unwrap_err()
                .contains("carries no such configuration")
        );
        assert_eq!(
            carried.read("lib/a.luau").as_deref(),
            Some(b"return 1".as_slice())
        );
        // carrying none is still carrying configuration: nothing where it runs is read
        let empty = CarriedSource::new(here(), BTreeMap::new()).with_files([]);
        assert_eq!(empty.read(".luaurc"), None);
        // nor is a library found where it runs: only what it carries
        let on_disk = CarriedSource::new(Arc::new(neoc_vm::resolve::FsSource), BTreeMap::new())
            .with_files([]);
        assert_eq!(on_disk.library_file("native/x.so"), None);
        // built before carried files, the file system's source finds the library where it runs, as it did; a
        // package's own files find none
        let legacy = CarriedSource::new(Arc::new(neoc_vm::resolve::FsSource), BTreeMap::new());
        assert_eq!(
            legacy.library_file("native/x.so").as_deref(),
            Some("native/x.so")
        );
        assert_eq!(
            CarriedSource::new(here(), BTreeMap::new()).library_file("native/x.so"),
            None
        );
        let former = CarriedSource::new(here(), BTreeMap::new());
        assert_eq!(
            former.read(".luaurc").as_deref(),
            Some(br#"{"aliases":{"x":"./elsewhere"}}"#.as_slice())
        );
        assert!(former.exists("lib/.config.luau") && !former.is_dir("native"));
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

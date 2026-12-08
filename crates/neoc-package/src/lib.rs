//! Packages of Luau files, the one implementation `neoc` and `NeoCloud` share.
//!
//! A [`Package`] is a set of files in memory, read from a directory, a `.zip`, a `.tar.gz` or a single bundle file
//! ([`bundle`]) under one set of safety limits:
//!
//! - the files may weigh [`MAX_FILES`] together, the archive [`MAX_ARCHIVE`], and it may hold [`MAX_ENTRIES`] entries;
//! - a path is at most [`MAX_PATH`] long and never absolute or `..`;
//! - links are never followed, hidden files and folders (dot-files, `node_modules`, `__MACOSX`, so macOS's `._name`
//!   files too) are left out;
//! - the manifest (`neoc.json` or `neocloud.json`) sits at the root or under the one folder that holds everything,
//!   which is then dropped.
//!
//! A package is a [`ModuleSource`], so the resolver in `neoc-vm-core` finds modules in it as it does on disk. This
//! crate holds no CLI and nothing of `NeoCloud`: what a package must contain (which files, which modules) is the
//! reader's to say.

pub mod bundle;
mod read;
mod scan;

use neoc_vm_core::resolve::{ModuleSource, normalize};
use serde_json::{Map, Value};
use std::{collections::BTreeMap, path::Path};

pub use scan::{literal_cpath_templates, literal_requires};

/// The most a package archive may weigh, compressed.
pub const MAX_ARCHIVE: usize = 64 * 1024 * 1024;
/// The most a package's files may weigh together, uncompressed.
pub const MAX_FILES: usize = 32 * 1024 * 1024;
/// The most entries (files, directories, links) a package may hold.
pub const MAX_ENTRIES: usize = 2_000;
/// The longest path inside a package.
pub const MAX_PATH: usize = 240;
/// The file names that hold a package's manifest.
pub const MANIFESTS: &[&str] = &["neoc.json", "neocloud.json"];
/// The entry module when the manifest names none.
pub const DEFAULT_ENTRY: &str = "main.luau";

/// Why a package could not be read or written.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PackageError(String);

impl PackageError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

/// The configuration files Luau reads aliases from (`.luaurc`, `.config.luau`): dot-files that are part of a package,
/// so its aliases lead where they do on disk.
pub const LUAU_CONFIGS: [&str; 2] = [".luaurc", ".config.luau"];

/// Whether `path` is one of Luau's configuration files ([`LUAU_CONFIGS`]), in any folder.
#[must_use]
pub fn is_luau_config(path: &str) -> bool {
    LUAU_CONFIGS.contains(&path.rsplit('/').next().unwrap_or(path))
}

/// Whether any part of a `/`-separated path is hidden: a dot-file (macOS's `._name` among them), `node_modules` or
/// `__MACOSX`. Never part of a package, unless the reader keeps Luau's configuration files ([`Configs::Keep`]).
#[must_use]
pub fn hidden(path: &str) -> bool {
    path.split('/').any(hides)
}

/// Whether one part of a path is hidden ([`hidden`]).
fn hides(part: &str) -> bool {
    part.starts_with('.') || part == "node_modules" || part == "__MACOSX"
}

/// Whether a reader leaves `path` out of the package: it is [`hidden`], and with [`Configs::Keep`] it is not one of
/// Luau's configuration files outside a hidden folder.
pub(crate) fn skipped(path: &str, configs: Configs) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let config = configs == Configs::Keep
        && LUAU_CONFIGS.contains(&name)
        && (folders.is_empty() || !folders.split('/').any(hides));
    hidden(path) && !config
}

/// Whether a reader keeps Luau's configuration files ([`LUAU_CONFIGS`]), which are dot-files and so hidden otherwise.
/// `neoc run` keeps them, so a package's aliases lead where they do on disk; the ingestion of `neocloud` leaves every hidden
/// file out, as it always has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Configs {
    /// Every hidden file is left out.
    #[default]
    Skip,
    /// `.luaurc` and `.config.luau` are kept, in any folder that is not hidden itself.
    Keep,
}

/// Whether `path` is a package's manifest file.
#[must_use]
pub(crate) fn is_manifest(path: &str) -> bool {
    MANIFESTS.contains(&path)
}

/// Whether `path` names a native library (`.so`, `.dylib`, `.dll`).
#[must_use]
pub(crate) fn is_native_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".so", ".dylib", ".dll"].iter().any(|extension| lower.ends_with(extension))
}

const ARCHIVE_EXTENSIONS: &[&str] = &[".tar.gz", ".tgz", ".zip"];

/// `name` without its extension, when it ends in one of `extensions` (any case).
fn stem<'a>(name: &'a str, extensions: &[&str]) -> Option<&'a str> {
    let lower = name.to_ascii_lowercase();
    let extension = extensions.iter().find(|extension| lower.ends_with(**extension))?;
    name.get(..name.len() - extension.len())
}

/// Whether a file name is an archive [`Package::from_bytes`] reads: a `.tar.gz`/`.tgz` or a `.zip`.
#[must_use]
pub fn is_archive_name(name: &str) -> bool {
    stem(name, ARCHIVE_EXTENSIONS).is_some()
}

/// Whether a file name is something [`Package::from_bytes`] reads: an archive, or a `.luau` bundle.
#[must_use]
pub fn is_package_name(name: &str) -> bool {
    is_archive_name(name) || stem(name, &[".luau"]).is_some()
}

/// A package file's name without its extension (`notes-1.tar.gz` is `notes-1`), or the name as it is.
#[must_use]
pub fn package_stem(name: &str) -> &str {
    stem(name, ARCHIVE_EXTENSIONS).or_else(|| stem(name, &[".luau"])).unwrap_or(name)
}

/// A package's files, by path from its root.
#[derive(Debug, Clone, Default)]
pub struct Package {
    files: BTreeMap<String, Vec<u8>>,
}

impl Package {
    /// The package a directory is. Only files `keep` names are read, besides the manifest and native libraries (which
    /// a reader must see to refuse them): a project folder may hold much that is not part of the package.
    pub fn from_dir(dir: &Path, keep: &dyn Fn(&str) -> bool) -> Result<Self, PackageError> {
        Self::from_dir_with(dir, keep, Configs::Skip)
    }

    /// [`from_dir`](Self::from_dir), keeping Luau's configuration files or not ([`Configs`]).
    pub fn from_dir_with(
        dir: &Path,
        keep: &dyn Fn(&str) -> bool,
        configs: Configs,
    ) -> Result<Self, PackageError> {
        Ok(Self { files: read::dir(dir, keep, configs)? })
    }

    /// The package in `bytes`, which is a `.tar.gz`, a `.zip`, or text: a bundle (its header is the manifest) or a plain
    /// script, which is a package of one file, `main.luau`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PackageError> {
        Self::from_bytes_with(bytes, Configs::Skip)
    }

    /// [`from_bytes`](Self::from_bytes), keeping Luau's configuration files or not ([`Configs`]).
    pub fn from_bytes_with(bytes: &[u8], configs: Configs) -> Result<Self, PackageError> {
        if bytes.len() > MAX_ARCHIVE {
            return Err(PackageError::new(format!("the package is over {} MiB", MAX_ARCHIVE / 1024 / 1024)));
        }
        let files = if bytes.starts_with(&[0x1f, 0x8b]) {
            read::tar_gz(bytes, configs)?
        } else if bytes.starts_with(b"PK\x03\x04") {
            read::zip(bytes, configs)?
        } else {
            return Self::from_script(bytes);
        };
        Ok(Self { files: Self::root(files) })
    }

    /// The package at `path`: a directory, or a file [`from_bytes`](Self::from_bytes) reads.
    pub fn open(path: &Path, keep: &dyn Fn(&str) -> bool) -> Result<Self, PackageError> {
        let unreadable = |e: std::io::Error| PackageError::new(format!("{}: {e}", path.display()));
        if std::fs::metadata(path).map_err(unreadable)?.is_dir() {
            return Self::from_dir(path, keep);
        }
        Self::from_bytes(&std::fs::read(path).map_err(unreadable)?)
    }

    /// A package of files already in memory, taken as they are.
    pub fn from_files(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        Self { files: files.into_iter().map(|(path, bytes)| (normalize(&path), bytes)).collect() }
    }

    fn from_script(bytes: &[u8]) -> Result<Self, PackageError> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| PackageError::new("the file is neither a .zip, a .tar.gz nor a Luau script"))?;
        let mut files = BTreeMap::from([(DEFAULT_ENTRY.to_owned(), bytes.to_vec())]);
        if let Some(manifest) = bundle::header(text) {
            let json = serde_json::to_vec(&manifest?).map_err(|e| PackageError::new(e.to_string()))?;
            files.insert(MANIFESTS[0].to_owned(), json);
        }
        Ok(Self { files })
    }

    /// An archive's files with the one folder that holds everything dropped, when the manifest isn't at the root: an
    /// archive is the project's files at its root (`tar czf app.tar.gz -C app .`) or under one folder
    /// (`tar czf app.tar.gz app`).
    fn root(files: BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
        if MANIFESTS.iter().any(|name| files.contains_key(*name)) {
            return files;
        }
        let Some(top) =
            files.keys().next().and_then(|path| path.split_once('/')).map(|(dir, _)| format!("{dir}/"))
        else {
            return files;
        };
        if !files.keys().all(|path| path.starts_with(&top)) {
            return files;
        }
        files
            .into_iter()
            .filter_map(|(path, bytes)| Some((path.strip_prefix(&top)?.to_owned(), bytes)))
            .collect()
    }

    /// Every file, by path.
    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    pub fn into_files(self) -> BTreeMap<String, Vec<u8>> {
        self.files
    }

    /// The paths of the native libraries in the package.
    pub fn natives(&self) -> Vec<&str> {
        self.files.keys().map(String::as_str).filter(|path| is_native_file(path)).collect()
    }

    /// The manifest: the first of `names` that is a file here, as a JSON object. `None` when there is none.
    ///
    /// # Errors
    /// The file is not a JSON object.
    pub fn manifest(&self, names: &[&str]) -> Result<Option<Map<String, Value>>, PackageError> {
        let Some((name, bytes)) =
            names.iter().find_map(|name| self.files.get(*name).map(|bytes| (*name, bytes)))
        else {
            return Ok(None);
        };
        match serde_json::from_slice(bytes) {
            Ok(Value::Object(manifest)) => Ok(Some(manifest)),
            Ok(_) => Err(PackageError::new(format!("{name} is not a JSON object"))),
            Err(e) => Err(PackageError::new(format!("{name} is not valid JSON: {e}"))),
        }
    }

    /// The entry module: the manifest's `main` (or `entry`), else `main.luau`.
    pub fn entry(manifest: &Map<String, Value>) -> String {
        ["main", "entry"]
            .iter()
            .find_map(|key| manifest.get(*key).and_then(Value::as_str))
            .unwrap_or(DEFAULT_ENTRY)
            .to_owned()
    }
}

impl ModuleSource for Package {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.files.get(&normalize(path)).cloned()
    }

    fn exists(&self, path: &str) -> bool {
        self.files.contains_key(&normalize(path))
    }

    fn is_dir(&self, path: &str) -> bool {
        neoc_vm_core::resolve::is_folder_of(self.files.keys(), path)
    }
}

#[cfg(test)]
mod tests;

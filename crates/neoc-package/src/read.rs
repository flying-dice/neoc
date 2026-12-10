//! Reading files into a package: from a directory, a `.tar.gz` or a `.zip`, under one set of limits.

use crate::{MAX_ENTRIES, MAX_FILES, MAX_PATH, PackageError, hidden, is_manifest, is_native_file};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read as _},
    path::Path,
};

pub(crate) type Files = BTreeMap<String, Vec<u8>>;

/// What has been read so far, against the limits.
#[derive(Default)]
struct Budget {
    entries: usize,
    total: usize,
}

impl Budget {
    /// Counts one entry of any kind (files, directories, links).
    fn entry(&mut self) -> Result<(), PackageError> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(PackageError::new(format!("the package holds more than {MAX_ENTRIES} entries")));
        }
        Ok(())
    }

    /// Counts a file of `size` bytes at `path`.
    fn file(&mut self, path: &str, size: usize) -> Result<(), PackageError> {
        self.total = self.total.saturating_add(size).saturating_add(path.len());
        if self.total > MAX_FILES {
            return Err(PackageError::new(format!(
                "the package's files are over {} MiB",
                MAX_FILES / 1024 / 1024
            )));
        }
        Ok(())
    }

    /// How many more bytes a file may have before the limit is passed, plus one so that passing it is seen.
    fn room(&self) -> u64 {
        u64::try_from(MAX_FILES.saturating_sub(self.total)).unwrap_or(u64::MAX).saturating_add(1)
    }
}

/// An entry's name as a path inside the package: `/`-separated, without `./`; `None` for the package's own root.
fn clean(name: &str) -> Result<Option<String>, PackageError> {
    let path = name.replace('\\', "/");
    let path = path.trim_start_matches("./");
    if path.starts_with('/') || path.split('/').any(|part| part == "..") || path.contains('\0') {
        return Err(PackageError::new(format!("the package holds an entry outside its directory: {name}")));
    }
    if path.len() > MAX_PATH {
        return Err(PackageError::new(format!(
            "the package holds a path over {MAX_PATH} characters: {}…",
            path.chars().take(40).collect::<String>()
        )));
    }
    let path = path.trim_end_matches('/');
    Ok((!path.is_empty()).then(|| path.to_owned()))
}

/// The files under `dir`, by path relative to it. Hidden files and links are skipped, and so is a file `keep` doesn't
/// name (a manifest and a native library are always named: the caller must see them to refuse them).
pub(crate) fn dir(dir: &Path, keep: &dyn Fn(&str) -> bool) -> Result<Files, PackageError> {
    fn walk(
        root: &Path,
        dir: &Path,
        keep: &dyn Fn(&str) -> bool,
        budget: &mut Budget,
        files: &mut Files,
    ) -> Result<(), PackageError> {
        let unreadable =
            |path: &Path, e: std::io::Error| PackageError::new(format!("{}: {e}", path.display()));
        for entry in std::fs::read_dir(dir).map_err(|e| unreadable(dir, e))? {
            let entry = entry.map_err(|e| unreadable(dir, e))?;
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|e| PackageError::new(e.to_string()))?
                .to_string_lossy()
                .replace('\\', "/");
            if hidden(&relative) {
                continue;
            }
            budget.entry()?;
            // `file_type` does not follow a link: a link is neither a file nor a directory here
            let kind = entry.file_type().map_err(|e| unreadable(&path, e))?;
            if kind.is_dir() {
                walk(root, &path, keep, budget, files)?;
            } else if kind.is_file() {
                // every file counts against the size limit, read or not: the limits are the folder's, not the reader's
                let size = entry.metadata().map_err(|e| unreadable(&path, e))?.len();
                budget.file(&relative, usize::try_from(size).unwrap_or(usize::MAX))?;
                if keep(&relative) || is_manifest(&relative) || is_native_file(&relative) {
                    files.insert(relative, std::fs::read(&path).map_err(|e| unreadable(&path, e))?);
                }
            }
        }
        Ok(())
    }
    let mut files = Files::new();
    walk(dir, dir, keep, &mut Budget::default(), &mut files)?;
    Ok(files)
}

/// The files of a `.tar.gz`, hidden ones left out.
pub(crate) fn tar_gz(bytes: &[u8]) -> Result<Files, PackageError> {
    // the decompressed stream is bounded too (headers and padding on top of the files), so a bomb of empty entries
    // can't grow without limit before the entry count is reached
    let stream_limit = u64::try_from(MAX_FILES + MAX_ENTRIES * 4096).unwrap_or(u64::MAX);
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(bytes).take(stream_limit));
    let broken = |e: std::io::Error| PackageError::new(format!("a broken .tar.gz: {e}"));
    let (mut budget, mut files) = (Budget::default(), Files::new());
    for entry in tar.entries().map_err(broken)? {
        budget.entry()?;
        let mut entry = entry.map_err(broken)?;
        // links, devices and directories carry no files; they are never followed, only skipped
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let name = entry.path().map_err(broken)?.to_string_lossy().into_owned();
        let Some(path) = clean(&name)? else { continue };
        if hidden(&path) {
            continue;
        }
        let size = usize::try_from(entry.size()).unwrap_or(usize::MAX);
        budget.file(&path, size)?;
        let mut content = Vec::with_capacity(size.min(MAX_FILES));
        entry.read_to_end(&mut content).map_err(broken)?;
        files.insert(path, content);
    }
    Ok(files)
}

/// The files of a `.zip`, hidden ones left out.
pub(crate) fn zip(
    bytes: &[u8],
    keep_luau_config: bool,
    subtree: Option<&str>,
) -> Result<Files, PackageError> {
    let broken = |e: &dyn std::fmt::Display| PackageError::new(format!("a broken .zip: {e}"));
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| broken(&e))?;
    let (mut budget, mut files) = (Budget::default(), Files::new());
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| broken(&e))?;
        if let Some(prefix) = subtree {
            let name = entry.name().map_err(|e| broken(&e))?;
            if !name.split_once('/').is_some_and(|(_, path)| path.starts_with(prefix)) {
                continue;
            }
        }
        budget.entry()?;
        // a link is a file whose mode says so (S_IFLNK); like the tar reader, skip it
        let link = entry.unix_mode().is_some_and(|mode| mode & 0o170_000 == 0o120_000);
        if entry.is_dir() || link {
            continue;
        }
        let name = entry.name().map_err(|e| broken(&e))?.into_owned();
        let Some(path) = clean(&name)? else { continue };
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", &path));
        let config = keep_luau_config && matches!(name, ".luaurc" | ".config.luau") && !hidden(parent);
        if hidden(&path) && !config {
            continue;
        }
        // the size a zip declares is the writer's word: read no more than the limit allows, whatever it says
        let mut content = Vec::new();
        (&mut entry).take(budget.room()).read_to_end(&mut content).map_err(|e| broken(&e))?;
        budget.file(&path, content.len())?;
        files.insert(path, content);
    }
    Ok(files)
}

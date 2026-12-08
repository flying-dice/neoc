//! Reading a sealed app: bounded, strict, and checked against its label before anything is used.

use super::{
    LABEL, Label, NtarError, Refusal, builtins_of, looks_native, native_problem, owner_of, path,
    seal::{TAR_LIMIT, encode_tar, within_limits},
    sha256_hex,
};
use crate::{MAX_ARCHIVE, MAX_ENTRIES, MAX_FILES, Package};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read as _,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// A sealed app that has been read and checked: its label, and its files, each hashed as the label says.
#[derive(Debug, Clone)]
pub struct App {
    label: Label,
    files: BTreeMap<String, Vec<u8>>,
    digest: String,
    /// The uncompressed tar exactly as the canonical check verified it (the label's own bytes included), which `digest` is of.
    tar: Vec<u8>,
}

/// The tar is bounded too (headers, padding and long names on top of the files): the most `seal` writes.
const STREAM_LIMIT: u64 = TAR_LIMIT as u64;

fn tar_of(bytes: &[u8]) -> Result<Vec<u8>, NtarError> {
    if bytes.len() > MAX_ARCHIVE {
        return Err(NtarError::malformed(format!("the app is over {} MiB", MAX_ARCHIVE / 1024 / 1024)));
    }
    if bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        return Err(NtarError::malformed(".zst is reserved: this reads .app.ntar and .app.ntar.gz"));
    }
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        if bytes.len() as u64 > STREAM_LIMIT {
            return Err(NtarError::malformed("the app is too big"));
        }
        return Ok(bytes.to_vec());
    }
    let mut tar = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .take(STREAM_LIMIT + 1)
        .read_to_end(&mut tar)
        .map_err(|e| NtarError::malformed(format!("a broken .gz: {e}")))?;
    if tar.len() as u64 > STREAM_LIMIT {
        return Err(NtarError::malformed("the app is too big once decompressed"));
    }
    Ok(tar)
}

/// The files of a tar, each a regular file with a clean path, in strict name order.
fn entries(tar: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, NtarError> {
    let broken = |e: std::io::Error| NtarError::malformed(format!("a broken tar: {e}"));
    let mut files = BTreeMap::new();
    let mut seen = 0usize;
    let mut total = 0usize;
    let mut previous: Option<String> = None;
    for entry in tar::Archive::new(tar).entries().map_err(broken)? {
        seen += 1;
        if seen > MAX_ENTRIES {
            return Err(NtarError::malformed(format!("the app holds more than {MAX_ENTRIES} entries")));
        }
        let mut entry = entry.map_err(broken)?;
        if entry.header().entry_type() != tar::EntryType::Regular {
            return Err(NtarError::malformed(
                "the app holds an entry that is not a regular file (a link, a folder, a device)",
            ));
        }
        let raw = String::from_utf8(entry.path_bytes().into_owned())
            .map_err(|_| NtarError::malformed("the app holds a path that is not UTF-8"))?;
        let name =
            path::clean(&raw).map_err(|e| NtarError::malformed(format!("the app holds a path {e}")))?;
        if name != raw {
            return Err(NtarError::malformed(format!("{raw}: not a clean path")));
        }
        if previous.as_ref().is_some_and(|before| *before >= name) {
            return Err(NtarError::malformed(format!("{name}: entries are not in name order, or repeat")));
        }
        // read no more than the limit allows, whatever the header declares
        let room = u64::try_from(MAX_FILES.saturating_sub(total)).unwrap_or(u64::MAX).saturating_add(1);
        let mut content = Vec::new();
        (&mut entry).take(room).read_to_end(&mut content).map_err(broken)?;
        total = total.saturating_add(content.len()).saturating_add(name.len());
        if total > MAX_FILES {
            return Err(NtarError::malformed(format!(
                "the app's files are over {} MiB",
                MAX_FILES / 1024 / 1024
            )));
        }
        previous = Some(name.clone());
        files.insert(name, content);
    }
    Ok(files)
}

impl App {
    /// Reads an `.app.ntar` or `.app.ntar.gz` and checks it, without running or resolving any of it: the limits, the
    /// canonical form, the label, every file's sha256, the built-in modules the label must name, and every native library
    /// against the label's target and ABI.
    ///
    /// # Errors
    /// [`NtarError::Malformed`] when it is not a canonical sealed app, or its label and files disagree;
    /// [`NtarError::Refused`] when it holds a native library that may not ship for its target.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, NtarError> {
        let tar = tar_of(bytes)?;
        let mut files = entries(&tar)?;
        within_limits(&files)?;
        let raw = files
            .remove(LABEL)
            .ok_or_else(|| NtarError::malformed(format!("no {LABEL}: this is not an .app.ntar")))?;
        let label = Label::from_bytes(&raw)?;
        // exactly the label's files, each as hashed
        if let Some(extra) = files.keys().find(|file| !label.files.contains_key(*file)) {
            return Err(NtarError::malformed(format!("{extra} is in the archive but not in {LABEL}")));
        }
        for (file, hash) in &label.files {
            let bytes = files.get(file).ok_or_else(|| {
                NtarError::malformed(format!("{file} is in {LABEL} but not in the archive"))
            })?;
            if sha256_hex(bytes) != *hash {
                return Err(NtarError::malformed(format!("{file}: does not match its sha256 in {LABEL}")));
            }
        }
        // the label must name every built-in module the files require by literal name
        let scanned = builtins_of(files.iter().map(|(path, bytes)| (path.as_str(), bytes.as_slice())));
        for (module, users) in &scanned {
            let missing: Vec<&String> = users
                .iter()
                .filter(|user| !label.builtins.get(module).is_some_and(|named| named.contains(user)))
                .collect();
            if !missing.is_empty() {
                let missing = missing.iter().map(|user| user.as_str()).collect::<Vec<_>>().join(", ");
                return Err(NtarError::malformed(format!(
                    "{module} is required by {missing}, which {LABEL} does not say"
                )));
            }
        }
        let problems = files
            .iter()
            .filter(|(file, bytes)| looks_native(file, bytes))
            .filter_map(|(file, bytes)| {
                native_problem(owner_of(file), label.target, &label.runtime, &label.abi, bytes)
            })
            .collect();
        Refusal::of(problems)?;
        // sealed means canonical: writing what was read gives the bytes read (order, metadata, padding, no extensions)
        let mut all = files.clone();
        all.insert(LABEL.to_owned(), raw);
        if encode_tar(&all).map_err(|e| NtarError::malformed(e.to_string()))? != tar {
            return Err(NtarError::malformed(
                "the tar is not in the canonical sealed form (fixed time, owner and mode)",
            ));
        }
        Ok(Self { label, files, digest: sha256_hex(&tar), tar })
    }

    /// What the app says about itself.
    #[must_use]
    pub fn label(&self) -> &Label {
        &self.label
    }

    /// The app's files, without `ntar.json`.
    #[must_use]
    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// The sha256 of the tar, whether it was read compressed or not: the key a run's grants and unpacked folder use.
    #[must_use]
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// The uncompressed tar the reader verified, byte for byte: what [`digest`](Self::digest) is the sha256 of. A runtime
    /// that keeps the app stores these bytes, not a tar written again from the parts (a label that is the same JSON in
    /// another layout is a different tar, and the canonical check accepted this one).
    #[must_use]
    pub fn tar(&self) -> &[u8] {
        &self.tar
    }

    /// The app's files as a [`Package`], to run from memory.
    #[must_use]
    pub fn into_package(self) -> Package {
        Package::from_files(self.files)
    }

    /// Unpacks the app to `dir`, once, and returns whether it did. `dir` is the app's own folder (named for its
    /// [`digest`](Self::digest)) in a private cache; nothing already there is trusted:
    ///
    /// - the cache folder (`dir`'s parent) is vetted first, whether or not `dir` is there already;
    /// - when `dir` is there, it is checked against the label: a real folder (not a link), with exactly the app's files,
    ///   regular files (no link) with the bytes the label hashes. If it is, nothing is written (`false`); if not, this
    ///   is an error, and nothing is changed or removed: the caller decides what to do with a folder it did not make;
    /// - otherwise the files are written into a new staging folder beside it, made for this call alone, every file created
    ///   exclusively, and the staging folder is renamed to `dir` when whole. A call that loses the race to another that
    ///   unpacked the same app checks the winner's folder as above.
    ///
    /// On Unix the folders and files are private to the user, and the cache folder (`dir`'s parent, made when absent) must
    /// not be writable by its group or others. The cache folder itself may be reached through a link: that is the
    /// operator's choice; nothing inside it is.
    ///
    /// # Errors
    /// A folder or file could not be made, the cache folder is writable by others, or `dir` is not this app.
    pub fn unpack(&self, dir: &Path) -> std::io::Result<bool> {
        // the cache folder is vetted first, whether or not the app's folder is in it already
        let parent =
            dir.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        private_folder(parent)?;
        match std::fs::symlink_metadata(dir) {
            Ok(_) => return self.check_unpacked(dir).map(|()| false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let staging = self.stage(parent)?;
        match std::fs::rename(&staging, dir) {
            Ok(()) => Ok(true),
            Err(rename) => {
                let _ = std::fs::remove_dir_all(&staging);
                // another process unpacked the same app first: its folder must be this app
                if std::fs::symlink_metadata(dir).is_ok() {
                    self.check_unpacked(dir).map(|()| false)
                } else {
                    Err(rename)
                }
            }
        }
    }

    /// Writes the files into a new folder in `parent`, made by this call alone, and returns it; on an error the folder is
    /// removed.
    fn stage(&self, parent: &Path) -> std::io::Result<PathBuf> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let staging = loop {
            let name = format!(
                ".ntar-{}-{}-{}.partial",
                &self.digest[..16],
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let candidate = parent.join(name);
            match make_folder(&candidate) {
                Ok(()) => break candidate,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        };
        let written = self.files.iter().try_for_each(|(file, bytes)| {
            // each path was cleaned when the archive was read (relative, no `..`), and the staging folder is new, so no
            // link is in it to follow
            let target = staging.join(file);
            std::fs::create_dir_all(target.parent().unwrap_or(&staging))?;
            write_new(&target, bytes)
        });
        match written {
            Ok(()) => Ok(staging),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&staging);
                Err(e)
            }
        }
    }

    /// Whether `dir` holds exactly this app: real folders and regular files only, each file as the label hashes it.
    fn check_unpacked(&self, dir: &Path) -> std::io::Result<()> {
        let wrong = |why: String| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("{} is not the unpacked app {}: {why}", dir.display(), self.digest),
            )
        };
        if !std::fs::symlink_metadata(dir)?.is_dir() {
            return Err(wrong("it is not a folder".to_owned()));
        }
        let mut seen = BTreeSet::new();
        let mut pending = vec![(dir.to_path_buf(), String::new())];
        while let Some((folder, prefix)) = pending.pop() {
            for entry in std::fs::read_dir(&folder)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let relative = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
                let kind = entry.file_type()?;
                if kind.is_dir() {
                    pending.push((entry.path(), relative));
                } else if kind.is_file() {
                    let Some(expected) = self.files.get(&relative) else {
                        return Err(wrong(format!("{relative} is not one of its files")));
                    };
                    // read no more than the file should hold
                    let mut found = Vec::new();
                    std::fs::File::open(entry.path())?
                        .take(expected.len() as u64 + 1)
                        .read_to_end(&mut found)?;
                    if found != *expected {
                        return Err(wrong(format!("{relative} has been changed")));
                    }
                    seen.insert(relative);
                } else {
                    return Err(wrong(format!("{relative} is a link or another kind of entry")));
                }
            }
        }
        match self.files.keys().find(|file| !seen.contains(*file)) {
            Some(missing) => Err(wrong(format!("{missing} is missing"))),
            None => Ok(()),
        }
    }
}

/// A new folder, private to the user on Unix; `AlreadyExists` when there is one.
fn make_folder(path: &Path) -> std::io::Result<()> {
    let builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut builder = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    builder.create(path)
}

/// A new file, made exclusively and private to the user on Unix.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

/// The cache folder: made private when absent; when there, a folder that its group and others cannot write to (on Unix).
fn private_folder(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(path)?;
    }
    let meta = std::fs::metadata(path)?;
    if !meta.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("{} is not a folder", path.display()),
        ));
    }
    #[cfg(unix)]
    if std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o022 != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("{} is writable by others: unpack into a private folder", path.display()),
        ));
    }
    Ok(())
}

//! The node's private cache: the one place a node keeps files it later trusts (stored archives, bundles, extracted native
//! libraries).
//!
//! A cache is rooted at a folder the operator supplies (`--bundle-cache`, by default below the node's data folder). The
//! root is made if it is missing (owner-only), resolved once to its absolute path, and must then be a real folder this
//! process owns that no group or other can write. Every folder below it that a caller names is checked the same way, on
//! every use, from the root down, and made owner-only if it is new; a file is reused only if it is a regular file this
//! process owns that no group or other can write, and then only after its bytes have been read and checked by the caller.
//! A path is returned to a caller only after the last check of it, and is the one the loader opens.
//!
//! Ownership is the process's own user id on Unix, learned from the owner of a file this process creates (no `unsafe`, no
//! `/proc`, so it is the same on Linux and macOS); when it cannot be learned the cache is refused, never used unchecked.
//! Windows nodes keep no native library (decision 009) and rely on the folder's access list: there the checks are that
//! a folder is a real folder and a file a regular file, not a link.

use std::{
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
};

/// A cache root that passed its checks.
#[derive(Debug, Clone)]
pub struct PrivateCache {
    root: PathBuf,
}

#[cfg(unix)]
fn process_uid() -> anyhow::Result<u32> {
    use std::os::unix::fs::MetadataExt as _;
    static UID: std::sync::OnceLock<Result<u32, String>> = std::sync::OnceLock::new();
    UID.get_or_init(|| {
        // an unnamed file this process makes is owned by this process's user
        tempfile::tempfile()
            .and_then(|file| file.metadata())
            .map(|meta| meta.uid())
            .map_err(|e| e.to_string())
    })
    .clone()
    .map_err(|e| anyhow::anyhow!("cannot tell which user this process is, so no cache can be trusted: {e}"))
}

/// Whether `meta` (of a folder or a file) is protected: owned by this process's user and not writable by group or other.
#[cfg(unix)]
fn protected(meta: &std::fs::Metadata) -> anyhow::Result<Option<&'static str>> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    if meta.uid() != process_uid()? {
        return Ok(Some("belongs to another user"));
    }
    Ok((meta.permissions().mode() & 0o022 != 0).then_some("can be written by others"))
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // the Unix signature
fn protected(_: &std::fs::Metadata) -> anyhow::Result<Option<&'static str>> {
    Ok(None)
}

/// `path` must be a real folder (not a link, not a file) that is protected.
fn check_dir(path: &Path) -> anyhow::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    anyhow::ensure!(meta.is_dir(), "{} is not a folder (a link, or a file)", path.display());
    if let Some(why) = protected(&meta)? {
        anyhow::bail!("{} {why}: refusing to keep libraries, archives or bundles in it", path.display());
    }
    Ok(())
}

/// A folder name a caller may give: one plain component.
fn plain(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\']) && !name.contains('\0')
}

fn make_private_dir(path: &Path) -> std::io::Result<()> {
    #[allow(unused_mut)] // it is set to owner-only on Unix
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    match builder.create(path) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => Err(e),
        _ => Ok(()),
    }
}

impl PrivateCache {
    /// Roots the cache at `root`: made (owner-only) if missing, resolved to its absolute path, and checked.
    ///
    /// # Errors
    /// The folder cannot be made or resolved, is not a real folder, belongs to another user, or can be written by others.
    pub fn open(root: &Path) -> anyhow::Result<Self> {
        #[allow(unused_mut)] // it is set to owner-only on Unix
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt as _;
            builder.mode(0o700);
        }
        builder.create(root)?;
        // the operator's own path may go through links (a data folder on another disk); what is used from here on is the
        // resolved absolute path, and what is below it may not
        let root = std::fs::canonicalize(root)?;
        check_dir(&root)?;
        Ok(Self { root })
    }

    /// The absolute root.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder `rel` below the root, each component made owner-only if it is missing and checked, root first.
    ///
    /// # Errors
    /// A component is not a plain name, or is a link, a file, another user's, or writable by others.
    pub fn dir(&self, rel: &[&str]) -> anyhow::Result<PathBuf> {
        check_dir(&self.root)?;
        let mut path = self.root.clone();
        for part in rel {
            anyhow::ensure!(plain(part), "{part:?} is not a plain folder name");
            path.push(part);
            if matches!(std::fs::symlink_metadata(&path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
            {
                make_private_dir(&path)?;
            }
            check_dir(&path)?;
        }
        Ok(path)
    }

    /// The bytes of the file `name` in `rel` when the whole chain is protected and the file is a regular file this process
    /// owns that no group or other can write, else `None` (the caller then fetches the bytes again).
    #[must_use]
    pub fn read(&self, rel: &[&str], name: &str) -> Option<Vec<u8>> {
        let dir = self.dir(rel).ok()?;
        plain(name).then_some(())?;
        read_file(&dir.join(name)).ok()
    }

    /// Puts `bytes` at `name` in `rel` and returns that absolute path. An existing file is kept only if it is protected and
    /// has exactly these bytes. Otherwise they are written to a fresh file made for this call alone (created exclusively,
    /// owner-only, so nothing already there is followed or written through), flushed, and renamed over `name`: whatever was
    /// there, a link included, is replaced without being opened. Concurrent callers each write their own file.
    ///
    /// # Errors
    /// The chain is not protected, `name` is not a plain name, or a write failed.
    pub fn publish(&self, rel: &[&str], name: &str, bytes: &[u8]) -> anyhow::Result<PathBuf> {
        anyhow::ensure!(plain(name), "{name:?} is not a plain file name");
        let dir = self.dir(rel)?;
        let file = dir.join(name);
        if read_file(&file).is_ok_and(|held| held == bytes) {
            return Ok(file);
        }
        let mut partial =
            tempfile::Builder::new().prefix(&format!(".{name}.")).suffix(".partial").tempfile_in(&dir)?;
        partial.write_all(bytes)?;
        partial.as_file().sync_all()?;
        let kept = |dir_ok: bool| dir_ok && read_file(&file).is_ok_and(|held| held == bytes);
        // where a file cannot be renamed over one that is open (Windows), a writer that lost the race finds the winner's
        // copy, which is these bytes: that is a kept file too. Anything else is an error.
        let renamed = partial.persist(&file).map_err(|e| e.error);
        let mut ok = false;
        for _ in 0..10 {
            ok = kept(self.dir(rel).is_ok());
            if ok || renamed.is_ok() && !cfg!(windows) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        anyhow::ensure!(
            ok,
            "{} was not kept as written{}",
            file.display(),
            renamed.err().map_or(String::new(), |e| format!(": {e}"))
        );
        Ok(file)
    }
}

/// The bytes of `path`, which must be a regular file (never a link) this process owns that no group or other can write,
/// checked on the path and again on the opened file.
///
/// # Errors
/// It is not that, or cannot be read.
pub fn read_file(path: &Path) -> anyhow::Result<Vec<u8>> {
    let meta = std::fs::symlink_metadata(path)?;
    anyhow::ensure!(meta.is_file(), "{} is not a regular file", path.display());
    if let Some(why) = protected(&meta)? {
        anyhow::bail!("{} {why}", path.display());
    }
    let mut file = std::fs::File::open(path)?;
    let opened = file.metadata()?;
    anyhow::ensure!(opened.is_file(), "{} is not a regular file", path.display());
    if let Some(why) = protected(&opened)? {
        anyhow::bail!("{} {why}", path.display());
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> PathBuf {
        let nanos =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        std::env::temp_dir().join(format!("neocloud-cache-{name}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn a_new_root_is_made_resolved_and_used_by_name_below_it() {
        let root = fresh("root");
        let cache = PrivateCache::open(&root.join("a/b")).unwrap();
        assert!(cache.root().is_absolute() && cache.root().is_dir());
        let file = cache.publish(&["native", "abc"], "m.so", b"library").unwrap();
        assert!(file.starts_with(cache.root()) && file.is_absolute());
        assert_eq!(cache.read(&["native", "abc"], "m.so").as_deref(), Some(b"library".as_slice()));
        assert_eq!(read_file(&file).unwrap(), b"library");
        // a second open of the same root is the same cache, and keeps what was there
        assert_eq!(
            PrivateCache::open(cache.root()).unwrap().read(&["native", "abc"], "m.so").unwrap(),
            b"library"
        );
        for bad in ["", ".", "..", "a/b", r"a\b"] {
            assert!(cache.publish(&[], bad, b"x").is_err() && cache.dir(&[bad]).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_kept_file_is_not_written_again_and_a_changed_one_is_replaced() {
        let cache = PrivateCache::open(&fresh("keep")).unwrap();
        let file = cache.publish(&["x"], "m.so", b"library").unwrap();
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(cache.publish(&["x"], "m.so", b"library").unwrap(), file);
        assert_eq!(
            std::fs::metadata(&file).unwrap().modified().unwrap(),
            before,
            "nothing was written again"
        );
        std::fs::write(&file, b"changed").unwrap();
        assert_eq!(cache.publish(&["x"], "m.so", b"library").unwrap(), file);
        assert_eq!(std::fs::read(&file).unwrap(), b"library");
        assert!(std::fs::read_dir(file.parent().unwrap()).unwrap().count() == 1, "no partial file is left");
    }

    #[test]
    fn concurrent_writers_each_use_their_own_file_and_all_find_a_whole_one() {
        let cache = PrivateCache::open(&fresh("race")).unwrap();
        let gate = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    gate.wait();
                    let file = cache.publish(&["x"], "m.so", &vec![7u8; 1 << 20]).unwrap();
                    assert_eq!(std::fs::read(file).unwrap().len(), 1 << 20);
                });
            }
        });
        assert_eq!(std::fs::read_dir(cache.dir(&["x"]).unwrap()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    mod unix {
        use super::*;
        use std::os::unix::fs::{PermissionsExt as _, symlink};

        #[test]
        fn what_is_made_is_owner_only_and_checked_with_the_process_uid() {
            use std::os::unix::fs::MetadataExt as _;
            let cache = PrivateCache::open(&fresh("mode")).unwrap();
            let file = cache.publish(&["a", "b"], "f", b"x").unwrap();
            for dir in [cache.dir(&["a"]).unwrap(), cache.dir(&["a", "b"]).unwrap()] {
                assert_eq!(std::fs::metadata(dir).unwrap().permissions().mode() & 0o077, 0);
            }
            let meta = std::fs::metadata(&file).unwrap();
            assert_eq!(meta.permissions().mode() & 0o177, 0);
            assert_eq!(meta.uid(), process_uid().unwrap());
        }

        #[test]
        fn a_file_that_others_can_write_is_not_reused_but_replaced() {
            let cache = PrivateCache::open(&fresh("filemode")).unwrap();
            let file = cache.publish(&["x"], "m.so", b"library").unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o666)).unwrap();
            assert!(read_file(&file).unwrap_err().to_string().contains("written by others"));
            assert!(cache.read(&["x"], "m.so").is_none());
            cache.publish(&["x"], "m.so", b"library").unwrap();
            assert_eq!(cache.read(&["x"], "m.so").unwrap(), b"library");
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o177, 0);
        }

        #[test]
        fn a_link_in_place_of_a_file_is_replaced_and_never_read_or_written_through() {
            let cache = PrivateCache::open(&fresh("filelink")).unwrap();
            let dir = cache.dir(&["x"]).unwrap();
            let outside = cache.root().join("elsewhere");
            std::fs::write(&outside, b"other").unwrap();
            symlink(&outside, dir.join("m.so")).unwrap();
            assert!(cache.read(&["x"], "m.so").is_none());
            cache.publish(&["x"], "m.so", b"library").unwrap();
            assert_eq!(std::fs::read(&outside).unwrap(), b"other");
            assert!(std::fs::symlink_metadata(dir.join("m.so")).unwrap().is_file());
            assert_eq!(cache.read(&["x"], "m.so").unwrap(), b"library");
        }

        #[test]
        fn every_folder_in_the_chain_is_checked_not_only_the_last() {
            let cache = PrivateCache::open(&fresh("chain")).unwrap();
            cache.publish(&["native", "abc"], "m.so", b"library").unwrap();
            // a middle folder that others can write
            let middle = cache.dir(&["native"]).unwrap();
            std::fs::set_permissions(&middle, std::fs::Permissions::from_mode(0o777)).unwrap();
            assert!(cache.dir(&["native", "abc"]).unwrap_err().to_string().contains("written by others"));
            assert!(cache.read(&["native", "abc"], "m.so").is_none());
            assert!(cache.publish(&["native", "abc"], "m.so", b"library").is_err());
            std::fs::set_permissions(&middle, std::fs::Permissions::from_mode(0o700)).unwrap();
            assert!(cache.read(&["native", "abc"], "m.so").is_some());
            // a folder that is a link
            let real = cache.root().join("real");
            std::fs::create_dir(&real).unwrap();
            symlink(&real, cache.root().join("linked")).unwrap();
            assert!(cache.dir(&["linked"]).unwrap_err().to_string().contains("not a folder"));
            assert!(cache.publish(&["linked", "abc"], "m.so", b"x").is_err());
            // and a root that others can write is not a cache
            let open = fresh("openroot");
            std::fs::create_dir_all(&open).unwrap();
            std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
            assert!(PrivateCache::open(&open).unwrap_err().to_string().contains("written by others"));
        }
    }
}

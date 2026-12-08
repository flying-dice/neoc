//! `neoc types`: the type definitions of every runtime API this neoc offers (`neoc_vm::types::tree`), written into a
//! project at `.neoc/types/` for luau-lsp, where the project's `.luaurc` aliases and its editor's settings point
//! (decision NEOC-749: in the project, not in the home folder, so neoc writes nothing new outside the project).
//! `neoc init` writes them too.

use std::path::{Path, PathBuf};

use clap::Args;

/// Where the definitions go, relative to the project.
pub const DIR: &str = ".neoc/types";

/// The file naming the neoc that wrote the definitions.
const VERSION: &str = "VERSION";

/// `neoc types`.
#[derive(Debug, Args)]
pub struct Types {
    /// The project to write them in: they go in its `.neoc/types/`, replacing what is there.
    #[arg(default_value = ".")]
    pub dir: PathBuf,
}

/// `neoc types`: writes them and says where, and what points at them.
///
/// # Errors
/// A file cannot be written.
pub fn run(args: &Types) -> Result<(), String> {
    let (target, count) = write(&args.dir)?;
    println!(
        "wrote {count} type definition files in {}",
        target.display()
    );
    println!(
        "point luau-lsp at them: .luaurc aliases \"neoc\": \"./{DIR}/{}\" and \"lute\": \"./{DIR}/{}\", and the \
         definitions file {DIR}/{} (luau-lsp.types.definitionFiles)",
        neoc_vm::types::NEOC,
        neoc_vm::types::LUTE,
        neoc_vm::types::GLOBALS
    );
    Ok(())
}

/// What a failed file operation on `path` says.
fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// Writes the definitions in `project`'s `.neoc/types/`, replacing that folder whole: they are made beside it and
/// renamed into place, so a reader never sees half a set, and the set that was there is kept until the new one is in
/// place (and put back if it cannot be). `.neoc` must be a folder of the project's own, not a link or a junction to
/// somewhere else. Returns the folder and how many files it holds.
///
/// # Errors
/// `.neoc` or `.neoc/types` leads outside the project, a folder cannot be made, or a file cannot be written or moved.
pub fn write(project: &Path) -> Result<(PathBuf, usize), String> {
    std::fs::create_dir_all(project).map_err(io(project))?;
    let parent = project.join(".neoc");
    match std::fs::create_dir(&parent) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(io(&parent)(e)),
        _ => {}
    }
    own_folder(&parent)?;
    let staged = tempfile::Builder::new()
        .prefix(".types-")
        .tempdir_in(&parent)
        .map_err(io(&parent))?;
    let files = neoc_vm::types::tree();
    for (path, text) in &files {
        let file = staged.path().join(path);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(io(folder))?;
        }
        std::fs::write(&file, text).map_err(io(&file))?;
    }
    let version = staged.path().join(VERSION);
    std::fs::write(&version, format!("{}\n", env!("CARGO_PKG_VERSION"))).map_err(io(&version))?;
    let target = parent.join("types");
    publish(staged, &target, |from, to| std::fs::rename(from, to)).map_err(|e| e.message)?;
    Ok((target, files.len() + 1))
}

/// Refuses `folder` unless it is a real folder: a link (or, on Windows, a junction or any other reparse point) could
/// lead the files outside the project.
///
/// # Errors
/// `folder` is a link or a reparse point, is not a folder, or cannot be read.
pub fn own_folder(folder: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(folder).map_err(io(folder))?;
    if meta.file_type().is_symlink() || is_reparse_point(&meta) {
        return Err(format!(
            "{}: is a link, and nothing is written through it",
            folder.display()
        ));
    }
    if !meta.is_dir() {
        return Err(format!("{}: is not a folder", folder.display()));
    }
    Ok(())
}

#[cfg(windows)]
fn is_reparse_point(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    /// `FILE_ATTRIBUTE_REPARSE_POINT`: a junction, a link, a mount point.
    const REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_meta: &std::fs::Metadata) -> bool {
    false
}

/// Why [`publish`] failed, and where the previous set was left when it could not be put back.
#[derive(Debug)]
struct Unpublished {
    message: String,
    kept: Option<PathBuf>,
}

/// What a failed file operation on `path` leaves [`publish`] with: nothing moved aside is kept.
fn failed(path: &Path) -> impl Fn(std::io::Error) -> Unpublished + '_ {
    move |e| Unpublished {
        message: io(path)(e),
        kept: None,
    }
}

/// Puts the `staged` set at `target` with `rename`. Whatever is at `target` (a folder, a file, a link, a junction) is
/// moved aside first by renaming it, which moves a link itself and never follows it, and moved back when the new set
/// cannot be put in place; it is deleted only once the new set is there. When it cannot be moved back either, it is
/// kept where it was moved and the error names that place.
fn publish(
    staged: tempfile::TempDir,
    target: &Path,
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), Unpublished> {
    let parent = target.parent().unwrap_or(Path::new("."));
    let mut aside = None;
    match std::fs::symlink_metadata(target) {
        Ok(_) => {
            let folder = tempfile::Builder::new()
                .prefix(".types-old-")
                .tempdir_in(parent)
                .map_err(failed(parent))?;
            let old = folder.path().join("types");
            rename(target, &old).map_err(failed(target))?;
            aside = Some((folder, old));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(failed(target)(e)),
    }
    if let Err(e) = rename(staged.path(), target) {
        let mut unpublished = failed(target)(e);
        if let Some((folder, old)) = aside
            && let Err(back) = rename(&old, target)
        {
            unpublished.message = format!(
                "{}; the previous one is kept at {}: {back}",
                unpublished.message,
                old.display()
            );
            // it stays where it is for the person to recover
            let _ = folder.keep();
            unpublished.kept = Some(old);
        }
        return Err(unpublished);
    }
    // the new set is in place: the staging folder is now `target`, and what was there goes with its folder (a link
    // in it is removed, not followed)
    let _ = staged.keep();
    drop(aside);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_definitions_are_written_with_the_version_and_replace_what_was_there() {
        let dir = tempfile::tempdir().unwrap();
        let stale = dir.path().join(DIR).join("neoc/gone.luau");
        std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
        std::fs::write(&stale, "old").unwrap();
        let (target, count) = write(dir.path()).unwrap();
        assert_eq!(target, dir.path().join(DIR));
        assert!(!stale.exists(), "the old set is replaced whole");
        assert!(target.join("neoc/fs.luau").is_file() && target.join("lute/fs.luau").is_file());
        assert!(target.join("globals.d.luau").is_file());
        let version = std::fs::read_to_string(target.join(VERSION)).unwrap();
        assert_eq!(version.trim(), env!("CARGO_PKG_VERSION"));
        assert_eq!(count, neoc_vm::types::tree().len() + 1);
        // nothing is left beside it
        let left: Vec<_> = std::fs::read_dir(dir.path().join(".neoc"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, vec![std::ffi::OsString::from("types")]);
    }

    #[test]
    fn the_previous_set_is_put_back_when_the_new_one_cannot_be_put_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("types");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("old.luau"), "old").unwrap();
        let staged = tempfile::Builder::new()
            .prefix(".types-")
            .tempdir_in(dir.path())
            .unwrap();
        std::fs::write(staged.path().join("new.luau"), "new").unwrap();
        let staged_path = staged.path().to_path_buf();
        let err = publish(staged, &target, |from, to| {
            if from == staged_path {
                Err(std::io::Error::other("refused"))
            } else {
                std::fs::rename(from, to)
            }
        })
        .unwrap_err()
        .message;
        assert!(err.contains("refused"), "{err}");
        assert_eq!(
            std::fs::read_to_string(target.join("old.luau")).unwrap(),
            "old"
        );
        // nothing is left beside it: the staged set and the moved-aside folder are gone
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, vec![std::ffi::OsString::from("types")]);
    }

    #[test]
    fn when_neither_the_new_nor_the_old_set_can_be_put_in_place_the_old_one_is_kept_and_named() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("types");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("old.luau"), "old").unwrap();
        let staged = tempfile::Builder::new()
            .prefix(".types-")
            .tempdir_in(dir.path())
            .unwrap();
        let err = publish(staged, &target, |from, to| {
            if to == target {
                Err(std::io::Error::other("refused"))
            } else {
                std::fs::rename(from, to)
            }
        })
        .unwrap_err();
        assert!(
            err.message.contains("the previous one is kept at"),
            "{err:?}"
        );
        let kept = err.kept.expect("the place it was kept");
        assert_eq!(
            std::fs::read_to_string(kept.join("old.luau")).unwrap(),
            "old"
        );
    }

    #[test]
    fn a_file_where_the_definitions_go_is_put_back_when_the_new_set_cannot_be_put_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("types");
        std::fs::write(&target, "mine").unwrap();
        let staged = tempfile::Builder::new()
            .prefix(".types-")
            .tempdir_in(dir.path())
            .unwrap();
        let staged_path = staged.path().to_path_buf();
        let err = publish(staged, &target, |from, to| {
            if from == staged_path {
                Err(std::io::Error::other("refused"))
            } else {
                std::fs::rename(from, to)
            }
        })
        .unwrap_err();
        assert!(
            err.message.contains("refused") && err.kept.is_none(),
            "{err:?}"
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "mine");
    }

    #[cfg(unix)]
    #[test]
    fn nothing_is_written_through_a_neoc_folder_that_is_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), dir.path().join(".neoc")).unwrap();
        let err = write(dir.path()).unwrap_err();
        assert!(err.contains("is a link"), "{err}");
        assert_eq!(
            std::fs::read_dir(elsewhere.path()).unwrap().count(),
            0,
            "nothing reached the link's target"
        );
    }

    #[test]
    fn a_neoc_that_is_a_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".neoc"), "mine").unwrap();
        let err = write(dir.path()).unwrap_err();
        assert!(err.contains("is not a folder"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_where_the_definitions_go_is_replaced_and_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        std::fs::write(elsewhere.path().join("keep.txt"), "mine").unwrap();
        std::fs::create_dir_all(dir.path().join(".neoc")).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), dir.path().join(DIR)).unwrap();
        write(dir.path()).unwrap();
        assert!(
            elsewhere.path().join("keep.txt").is_file(),
            "what the link pointed at is untouched"
        );
        assert!(dir.path().join(DIR).join("neoc/fs.luau").is_file());
    }
}

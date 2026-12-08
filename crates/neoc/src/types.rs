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
/// renamed into place, so a reader never sees half a set. Returns the folder and how many files it holds.
///
/// # Errors
/// A folder cannot be made, or a file cannot be written or moved.
pub fn write(project: &Path) -> Result<(PathBuf, usize), String> {
    let parent = project.join(".neoc");
    let target = parent.join("types");
    std::fs::create_dir_all(&parent).map_err(io(&parent))?;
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
    // a link at `.neoc/types` is removed, not followed
    match std::fs::symlink_metadata(&target) {
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(&target).map_err(io(&target))?,
        Ok(_) => std::fs::remove_file(&target).map_err(io(&target))?,
        Err(_) => {}
    }
    let staged = staged.keep();
    std::fs::rename(&staged, &target).map_err(io(&target))?;
    Ok((target, files.len() + 1))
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

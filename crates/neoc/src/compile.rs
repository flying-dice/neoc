//! `neoc compile`: one executable of an app, made from pieces that are already built, with no compiler in it.
//!
//! It is a copy of this `neoc` with a payload appended (`@neoc/compile`'s, see `neoc-vm-lib-compile`): the app as a bundle
//! (the entry and every Luau file it requires, as `neoc bundle` writes them), the modules `neoc.json` allows, and the
//! native libraries among them, which are found on `package.cpath` (`LUA_CPATH`, and the templates the app's own Luau
//! gives it) where the user's own `cargo build --release` put them. When the executable starts it extracts the
//! libraries to the cache (`native.rs`, the code `neoc run app.zip` uses), puts them first on `package.cpath` and loads
//! them as any library, ABI check included. Nothing is built here: a library that is not built yet is an
//! error that says so.

use std::path::{Path, PathBuf};

use clap::Args;
use neoc_package::literal_cpath_templates;
use neoc_vm::PackageConfig;
use neoc_vm::modules::lib::compile::{Allowed, Native, pack};
use neoc_vm::resolve::{expand, templates};

use crate::config::FILE_NAME;
use crate::package::Project;

/// `neoc compile`.
#[derive(Debug, Args)]
pub struct Compile {
    /// The app's folder (where `neoc.json` is).
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// The script the executable runs.
    #[arg(long, default_value = "main.luau")]
    pub entry: String,
    /// The executable to write. Default: the folder's name, in the folder.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// The library of the native module `name`, found on `cpath` and checked to be one this neoc can load.
fn library(cpath: &str, name: &str) -> Result<Native, String> {
    let files: Vec<String> = templates(cpath)
        .map(|template| expand(template, name))
        .collect();
    let Some(path) = files.iter().find(|file| Path::new(file).is_file()) else {
        return Err(format!(
            "native module `{name}` is allowed in {FILE_NAME} but is not built: looked for {}. Build it first, with \
             `cargo build --release` in its crate, or take it out of \"allow\"",
            files.join(", ")
        ));
    };
    neoc_native::check(path, name)?;
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let file = path.rsplit('/').next().unwrap_or(path).to_owned();
    Ok(Native { file, bytes })
}

/// Writes the executable and returns where.
///
/// # Errors
/// `neoc.json` or the entry cannot be read, a native module it allows is not built (or was built for another neoc), or
/// the executable cannot be written.
pub fn run(args: &Compile) -> Result<PathBuf, String> {
    // an output given relative is relative to where the person is, not to the app
    let output = match &args.output {
        Some(output) => output.clone(),
        None => args.dir.join(crate::init::folder_name(&args.dir)?),
    };
    let output = std::path::absolute(output).map_err(|e| e.to_string())?;
    // paths in the project are in the working directory's namespace
    std::env::set_current_dir(&args.dir).map_err(|e| format!("{}: {e}", args.dir.display()))?;
    let project = Project::open()?;
    let entry = Path::new(&args.entry);
    if !entry.is_file() {
        return Err(format!(
            "{}: there is no script to run (--entry)",
            entry.display()
        ));
    }
    let source = project.bundle(entry)?;
    let allow = project
        .config
        .as_ref()
        .map_or_default(|config| config.allow.clone());
    // a bare name is a native module; the built-in ones carry their namespace. Where it is built is where the app
    // points `package.cpath` (the bundle holds every script), then `LUA_CPATH`.
    let cpath =
        literal_cpath_templates(&source).join(";") + ";" + &PackageConfig::default().cpath();
    let mut natives = Vec::new();
    for name in allow
        .iter()
        .filter(|name| !neoc_vm::modules::is_scoped(name))
    {
        natives.push(library(&cpath, name)?);
    }
    let stub = std::env::current_exe().map_err(|e| format!("cannot find neoc itself: {e}"))?;
    pack(
        &stub,
        source.as_bytes(),
        Some(Allowed {
            allow: &allow,
            natives: &natives,
        }),
        &output,
    )
    .map_err(|e| e.to_string())?;
    Ok(output)
}

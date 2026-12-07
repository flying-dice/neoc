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
use crate::errors::NeocError;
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

/// Why `neoc compile` wrote no executable.
#[derive(Debug)]
pub enum Failure {
    /// `neoc.json` grants a module neoc has no such name for (`lib:json`, `@neoc/jsn`): refused as `neoc run` refuses
    /// it (`neoc::E0005`).
    Refused(Box<NeocError>),
    /// Anything else, in a line.
    Error(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Error(message)
    }
}

impl Failure {
    /// What stderr gets: the refusal as its diagnostic, anything else as `error: <what>`.
    pub fn report(self) -> String {
        match self {
            Self::Refused(refusal) => format!("{:?}", miette::Report::new(*refusal)),
            Self::Error(message) => format!("error: {message}"),
        }
    }
}

/// The grants of `allow` that are native libraries to find and bundle: the bare names. A built-in grant carries its
/// scope (`@neoc/time`, `@lute/system`) and is in neoc already. A scoped or namespaced name that is no module of neoc's,
/// a former built-in name (`lib:json`) included, is refused first, as `neoc run` refuses it, so it is never looked for
/// as a library that is "not built".
fn native_grants<'a>(allow: &'a [String], origin: &str) -> Result<Vec<&'a str>, Box<NeocError>> {
    crate::check_known(allow, origin)?;
    Ok(allow
        .iter()
        .map(String::as_str)
        .filter(|name| !neoc_vm::modules::is_scoped(name))
        .collect())
}

/// Writes the executable and returns where.
///
/// # Errors
/// `neoc.json` or the entry cannot be read, `neoc.json` grants a module neoc has no such name for, a native module it
/// allows is not built (or was built for another neoc), or the executable cannot be written.
pub fn run(args: &Compile) -> Result<PathBuf, Failure> {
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
        return Err(Failure::Error(format!(
            "{}: there is no script to run (--entry)",
            entry.display()
        )));
    }
    let source = project.bundle(entry)?;
    let (allow, origin) = project.config.as_ref().map_or_else(
        || (Vec::new(), FILE_NAME.to_owned()),
        |config| (config.allow.clone(), config.path.display().to_string()),
    );
    // Where a native library is built is where the app points `package.cpath` (the bundle holds every script), then
    // `LUA_CPATH`.
    let cpath =
        literal_cpath_templates(&source).join(";") + ";" + &PackageConfig::default().cpath();
    let mut natives = Vec::new();
    for name in native_grants(&allow, &origin).map_err(Failure::Refused)? {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn grants(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn only_a_bare_grant_is_a_native_library_to_bundle() {
        let allow = grants(&["@neoc/time", "@lute/system", "my_lib"]);
        assert_eq!(
            native_grants(&allow, "neoc.json").map_err(|e| e.to_string()),
            Ok(vec!["my_lib"])
        );
        assert_eq!(
            native_grants(&[], "neoc.json").map_err(|e| e.to_string()),
            Ok(Vec::new())
        );
    }

    #[test]
    fn a_former_built_in_name_is_refused_with_its_new_name_not_looked_for_as_a_library() {
        let Err(refused) = native_grants(&grants(&["my_lib", "lib:json"]), "neoc.json") else {
            panic!("lib:json was taken for a library");
        };
        let report = Failure::Refused(refused).report();
        assert!(report.contains("neoc::E0005"), "{report}");
        assert!(
            report.contains(r#"unknown module "lib:json" in neoc.json"#),
            "{report}"
        );
        assert!(report.contains("lib:json is now @neoc/json"), "{report}");
        assert!(!report.contains("not built"), "{report}");
    }

    #[test]
    fn an_unknown_scoped_or_namespaced_grant_is_refused() {
        for name in ["@neoc/jsn", "@acme/x", "neocloud:kv"] {
            let allow = grants(&[name]);
            let refused = native_grants(&allow, "neoc.json").map_err(|e| *e);
            assert!(
                matches!(&refused, Err(NeocError::UnknownAllowed { message, .. })
                    if message == &format!("unknown module {name:?} in neoc.json")),
                "{name}: {refused:?}"
            );
        }
    }

    #[test]
    fn any_other_failure_is_reported_as_an_error_line() {
        let failure = Failure::from("main.luau: there is no script to run (--entry)".to_owned());
        assert_eq!(
            failure.report(),
            "error: main.luau: there is no script to run (--entry)"
        );
    }
}

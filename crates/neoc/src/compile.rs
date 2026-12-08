//! `neoc compile`: one executable of an app, made from pieces that are already built, with no compiler in it.
//!
//! It is a copy of this `neoc` with a payload appended (`@neoc/compile`'s, see `neoc-vm-lib-compile`): the app as a bundle
//! (the entry and every Luau file it requires, as `neoc bundle` writes them), the modules `neoc.json` allows, and the
//! native libraries among them. A library is found where the bundled scripts' literal `require` of a path or an alias
//! leads (`require("@my_lib")` with `.luaurc` `{"aliases": {"my_lib": "./native/my_lib"}}`), and is carried at that
//! path with the `.luaurc` files that say so; one not reached that way is looked for on `package.cpath` (`LUA_CPATH`,
//! and the templates the app's own Luau gives it) where the user's own `cargo build --release` put it. When the
//! executable starts it extracts the libraries to the cache (`native.rs`, the code `neoc run app.zip` uses), reaches
//! each at its path in the app, puts them first on `package.cpath` and loads them as any library, ABI check included.
//! Nothing is built here: a library that is not built yet is an error that says so.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use clap::Args;
use neoc_package::{bundle, literal_cpath_templates, literal_requires};
use neoc_vm::PackageConfig;
use neoc_vm::modules::lib::compile::{Allowed, Native, pack};
use neoc_vm::package::module_of_file;
use neoc_vm::resolve::{NATIVE_EXTENSION, child, expand, normalize, templates};

use crate::config::{Config, FILE_NAME};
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

/// The aliases no `.luaurc` defines: neoc's and Lute's own, and Luau's `@self`.
const RESERVED_ALIASES: [&str; 5] = ["neoc", "lute", "std", "batteries", "self"];

/// What the bundled scripts reach by a literal `require` of a path or an alias, as the executable will resolve it
/// where it runs: the native libraries (their paths, relative to the app's folder and normalised as `require`
/// normalises them), and the `.luaurc` files read on the way.
#[derive(Debug, Default, PartialEq, Eq)]
struct Reached {
    libraries: BTreeSet<String>,
    configs: BTreeSet<String>,
}

/// The folder `file` (a normalised path) is in: `""` for the app's folder.
fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The folder a `require` of `spec` from a file in `folder` names, when it is a path (`./x`, `../x`) or an alias a
/// `.luaurc` defines (`@x`, `@x/y`), with each `.luaurc` read on the way recorded in `configs`. The nearest `.luaurc`
/// that defines the alias wins, from `folder` up to the app's folder, and its value is relative to that file's folder,
/// as Luau has it; alias names are matched whatever their case. (A `.config.luau` is not read: a library it leads to
/// is looked for on `package.cpath`.)
fn resolve_literal(
    root: &Path,
    spec: &str,
    folder: &str,
    configs: &mut BTreeSet<String>,
) -> Option<String> {
    if spec.starts_with("./") || spec.starts_with("../") {
        return Some(normalize(&child(folder, spec)));
    }
    let named = spec.strip_prefix('@')?;
    let (alias, rest) = named.split_once('/').unwrap_or((named, ""));
    let alias = alias.to_ascii_lowercase();
    if RESERVED_ALIASES.contains(&alias.as_str()) {
        return None;
    }
    let mut at = folder.to_owned();
    loop {
        let config = normalize(&child(&at, ".luaurc"));
        if let Ok(text) = std::fs::read_to_string(root.join(&config)) {
            configs.insert(config);
            let value = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .and_then(|json| {
                    json.get("aliases")?
                        .as_object()?
                        .iter()
                        .find(|(name, _)| name.to_ascii_lowercase() == alias)
                        .and_then(|(_, value)| value.as_str().map(str::to_owned))
                });
            if let Some(value) = value {
                let base = if value.starts_with('/') {
                    normalize(&value)
                } else {
                    normalize(&child(&at, &value))
                };
                return Some(if rest.is_empty() {
                    base
                } else {
                    normalize(&child(&base, rest))
                });
            }
        }
        if at.is_empty() {
            return None;
        }
        at = folder_of(&at).to_owned();
    }
}

/// What the bundle `source`'s files reach (see [`Reached`]), read from the app's folder `root`.
fn reached(root: &Path, source: &str) -> Reached {
    let mut reached = Reached::default();
    for chunk in bundle::chunks(source) {
        let folder = folder_of(&normalize(chunk.file)).to_owned();
        for spec in literal_requires(chunk.text) {
            let Some(path) = resolve_literal(root, &spec, &folder, &mut reached.configs) else {
                continue;
            };
            let library = format!("{path}.{NATIVE_EXTENSION}");
            if root.join(&library).is_file() {
                reached.libraries.insert(library);
            }
        }
    }
    reached
}

/// The libraries among `reached` that are the native module `name`, each checked to be one this neoc can load and
/// carried at its path in the app.
fn reached_libraries(reached: &Reached, name: &str) -> Result<Vec<Native>, String> {
    reached
        .libraries
        .iter()
        .filter(|path| module_of_file(path) == name)
        .map(|path| {
            neoc_native::check(path, name)?;
            let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
            Ok(Native {
                file: path.clone(),
                bytes,
            })
        })
        .collect()
}

/// The `.luaurc` files `reached` read, carried at their paths so the executable's aliases lead where they did here.
fn configs(reached: &Reached) -> Result<Vec<Native>, String> {
    reached
        .configs
        .iter()
        .map(|path| {
            let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
            Ok(Native {
                file: path.clone(),
                bytes,
            })
        })
        .collect()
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

/// What `neoc.json` grants, and where that was written, as a refusal names it: nothing, from `neoc.json`, when the app
/// has none.
fn granted_in(config: Option<&Config>) -> (Vec<String>, String) {
    config.map_or_else(
        || (Vec::new(), FILE_NAME.to_owned()),
        |config| (config.allow.clone(), config.path.display().to_string()),
    )
}

/// The native libraries to bundle for the grants `allow` (written in `origin`): each where the app's `require` of a
/// path or an alias reaches it ([`reached`]), else found on `cpath`. A grant neoc has no such name for is refused
/// before any is looked for.
fn natives(
    reached: &Reached,
    cpath: &str,
    allow: &[String],
    origin: &str,
) -> Result<Vec<Native>, Failure> {
    let mut natives = Vec::new();
    for name in native_grants(allow, origin).map_err(Failure::Refused)? {
        let found = reached_libraries(reached, name)?;
        if found.is_empty() {
            natives.push(library(cpath, name)?);
        } else {
            natives.extend(found);
        }
    }
    Ok(natives)
}

/// Writes the executable and returns where.
///
/// coverage: it changes the process's working directory and copies the running executable, so the integration tests
/// (`tests/package.rs`) drive it; what it decides is unit-tested ([`granted_in`], [`natives`], [`Failure::report`]).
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
    let (allow, origin) = granted_in(project.config.as_ref());
    // Where a native library is built is where the app points `package.cpath` (the bundle holds every script), then
    // `LUA_CPATH`.
    let cpath =
        literal_cpath_templates(&source).join(";") + ";" + &PackageConfig::default().cpath();
    let reached = reached(Path::new("."), &source);
    let natives = natives(&reached, &cpath, &allow, &origin)?;
    let files = configs(&reached)?;
    let stub = std::env::current_exe().map_err(|e| format!("cannot find neoc itself: {e}"))?;
    pack(
        &stub,
        source.as_bytes(),
        Some(Allowed {
            allow: &allow,
            natives: &natives,
            files: &files,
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
    fn the_grants_are_neoc_jsons_and_named_by_its_path() {
        assert_eq!(granted_in(None), (Vec::new(), "neoc.json".to_owned()));
        let config = Config::parse(
            Path::new("app/neoc.json"),
            r#"{ "allow": ["@neoc/fs", "my_lib"] }"#,
        )
        .unwrap();
        assert_eq!(
            granted_in(Some(&config)),
            (grants(&["@neoc/fs", "my_lib"]), "app/neoc.json".to_owned())
        );
    }

    #[test]
    fn a_native_library_is_looked_for_only_after_every_grant_is_known() {
        let nowhere = "/nonexistent/neoc-compile-test/?.so";
        let none = Reached::default();
        let Ok(none) = natives(
            &none,
            nowhere,
            &grants(&["@neoc/time", "@lute/system"]),
            "neoc.json",
        ) else {
            panic!("a built-in grant was looked for as a library");
        };
        assert!(none.is_empty());
        let Err(Failure::Refused(_)) = natives(
            &Reached::default(),
            nowhere,
            &grants(&["lib:json"]),
            "neoc.json",
        ) else {
            panic!("lib:json was not refused");
        };
        let Err(Failure::Error(missing)) = natives(
            &Reached::default(),
            nowhere,
            &grants(&["my_lib"]),
            "neoc.json",
        ) else {
            panic!("an unbuilt library was not reported");
        };
        assert!(
            missing.contains("native module `my_lib` is allowed in neoc.json but is not built"),
            "{missing}"
        );
    }

    /// The files of a scratch app folder.
    fn app(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = dir.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        dir
    }

    #[test]
    fn a_path_is_relative_to_the_requiring_files_folder() {
        let dir = app(&[]);
        let mut configs = BTreeSet::new();
        let resolve = |spec, folder, configs: &mut BTreeSet<String>| {
            resolve_literal(dir.path(), spec, folder, configs)
        };
        assert_eq!(
            resolve("./native/x", "", &mut configs).as_deref(),
            Some("native/x")
        );
        assert_eq!(
            resolve("../x", "src/a", &mut configs).as_deref(),
            Some("src/x")
        );
        assert_eq!(resolve("x", "", &mut configs), None);
        assert_eq!(resolve("@x", "", &mut configs), None);
        assert!(configs.is_empty());
    }

    #[test]
    fn the_nearest_luaurc_that_defines_an_alias_wins_relative_to_its_folder() {
        let dir = app(&[
            (
                ".luaurc",
                r#"{"aliases": {"Libs": "./native", "top": "/opt/x"}}"#,
            ),
            ("src/.luaurc", r#"{"aliases": {"other": "./o"}}"#),
            ("src/deep/.luaurc", r#"{"aliases": {"libs": "../vendor"}}"#),
        ]);
        let mut configs = BTreeSet::new();
        let resolve = |spec, folder, configs: &mut BTreeSet<String>| {
            resolve_literal(dir.path(), spec, folder, configs)
        };
        assert_eq!(
            resolve("@libs/my_lib", "src", &mut configs).as_deref(),
            Some("native/my_lib")
        );
        assert_eq!(
            configs,
            BTreeSet::from(["src/.luaurc".to_owned(), ".luaurc".to_owned()])
        );
        assert_eq!(
            resolve("@LIBS/my_lib", "src/deep", &mut configs).as_deref(),
            Some("src/vendor/my_lib")
        );
        assert_eq!(resolve("@top", "", &mut configs).as_deref(), Some("/opt/x"));
        assert_eq!(resolve("@missing/x", "src", &mut configs), None);
        assert_eq!(resolve("@neoc/fs", "", &mut configs), None);
    }

    #[test]
    fn a_library_is_reached_where_a_literal_require_leads_and_carried_at_that_path() {
        let library = format!("native/my_lib.{NATIVE_EXTENSION}");
        let dir = app(&[
            (".luaurc", r#"{"aliases": {"mine": "./native/my_lib"}}"#),
            (library.as_str(), "not a library"),
        ]);
        let source = "--[[neoc-chunk main.luau]]\nlocal a = require(\"@mine\")\nlocal b = require(\"./nothing\")\n";
        let reached = reached(dir.path(), source);
        assert_eq!(reached.libraries, BTreeSet::from([library]));
        assert_eq!(reached.configs, BTreeSet::from([".luaurc".to_owned()]));
        // only the grant's own library is carried, and it is checked first: this one is not a library
        assert!(reached_libraries(&reached, "other").unwrap().is_empty());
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

//! `neoc bundle`, and `neoc run` of a package: a directory, a `.zip` or a `.tar.gz`.
//!
//! Reading a package, its limits and the bundle format are `neoc-package`'s. A package runs its entry (`main.luau`, or
//! `main` in its `neoc.json`) with `require` reading the package's files (`./` in `package.path` is its root). The
//! modules its `neoc.json` allows are a request: the first run asks once about all of them, and the answer is kept in
//! the trust store (below). A package carries no native library (decision 041, NEOC-728): one that holds a `.so`,
//! `.dylib` or `.dll` is refused before anything runs or is asked ([`no_natives`]). An "allow always" answer
//! is written to the package's own `neoc.json` when it is a directory; an archive cannot be changed, so the answer is
//! kept in the trust store (`~/.config/neoc/trust/<sha256 of the archive>.json`) and read on later runs of that archive.
//! What was accepted of a package's request is kept there too: for an archive in the same file, for a directory in one
//! named for the hash of its path.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Args;
use neoc_package::{MANIFESTS, Package, bundle};
use neoc_vm::PackageConfig;
use neoc_vm::resolve::{FsSource, ModuleSource, normalize};
use serde_json::{Map, Value};

use crate::config::{self, Config, FILE_NAME};
use crate::errors::NeocError;
use crate::host::{
    block_on_runtime, drain_scheduler, engine_with_args, install_shutdown_handler, package_config,
    report_error, run_script,
};
use crate::permissions::Answer;
use crate::{
    PermissionFlags, check_flags, check_known, dirs, native, policy_for, terminal_prompter,
};

/// What `neoc bundle` takes.
#[derive(Debug, Args)]
pub struct Bundle {
    /// The script to start from; the Luau files it requires go into the bundle.
    entry: PathBuf,
    /// The file to write.
    #[arg(short, long)]
    output: PathBuf,
}

/// The project at the working directory: its `neoc.json`. What `neoc bundle` and `neoc compile` start from.
pub struct Project {
    cwd: PathBuf,
    pub config: Option<Config>,
}

impl Project {
    /// The project the process is run in.
    pub fn open() -> Result<Self, String> {
        let cwd = std::env::current_dir()
            .map_err(|e| format!("cannot read the working directory: {e}"))?;
        let config = Config::discover(&cwd).map_err(|e| e.to_string())?;
        Ok(Self { cwd, config })
    }

    /// The bundle of `entry` and every Luau file it requires, with the project's manifest in its header. A `require`
    /// with a computed name can't be followed: each is a warning on stderr, naming the file and line.
    pub fn bundle(&self, entry: &Path) -> Result<String, String> {
        // paths are in the working directory's namespace, as `neoc run` has them
        let entry = entry.strip_prefix(&self.cwd).unwrap_or(entry);
        let manifest = header_manifest(&self.cwd, self.config.as_ref())?;
        // the files that become modules are the ones a run here would find: by the `package.path` it would start with
        let path = PackageConfig::default().path();
        let built = bundle::build(&entry.to_string_lossy(), &FsSource, &path, &manifest)
            .map_err(|e| e.to_string())?;
        for warning in &built.warnings {
            eprintln!("warning: {warning}");
        }
        Ok(built.text)
    }
}

/// Writes the bundle of `args.entry` to `args.output`.
pub fn bundle(args: &Bundle) -> Result<PathBuf, String> {
    let text = Project::open()?.bundle(&args.entry)?;
    std::fs::write(&args.output, text).map_err(|e| format!("{}: {e}", args.output.display()))?;
    Ok(args.output.clone())
}

/// What the bundle's header carries: a `neocloud.json` beside the script (its `apis`, `vars`, `crons` ... are what `NeoCloud`
/// reads from a bundle), and the modules `neoc.json` allows. Not where the entry is: the bundle has settled it.
fn header_manifest(cwd: &Path, config: Option<&Config>) -> Result<Map<String, Value>, String> {
    let mut manifest = match std::fs::read(cwd.join("neocloud.json")) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(Value::Object(manifest)) => manifest,
            _ => return Err("neocloud.json is not a JSON object".to_owned()),
        },
        Err(_) => Map::new(),
    };
    for settled in ["main", "entry"] {
        manifest.remove(settled);
    }
    if let Some(config) = config.filter(|config| !config.allow.is_empty()) {
        manifest.insert("allow".to_owned(), serde_json::json!(config.allow));
    }
    Ok(manifest)
}

/// Whether `neoc run` is given a package: a directory, a `.zip` or a `.tar.gz`. (A bundle is a script.)
pub fn is_package_path(path: &str) -> bool {
    Path::new(path).is_dir() || neoc_package::is_archive_name(path)
}

/// Runs the package at `path` with `flags` over what its `neoc.json` allows. Exits the process on failure.
pub fn run(path: &str, args: Vec<String>, flags: &PermissionFlags) {
    let launch = prepare(path, flags).unwrap_or_else(|e| report_error(*e));
    block_on_runtime("package", async move { launch.run(&args).await });
}

/// A package ready to run: the engine's rules and the entry's source.
struct Launch {
    /// The package's path as it was given, which `@lute/process.args` starts with.
    path: String,
    package: Arc<Package>,
    config: PackageConfig,
    entry: String,
    source: String,
}

pub(crate) fn runtime_error(message: impl std::fmt::Display) -> Box<NeocError> {
    Box::new(NeocError::Runtime(message.to_string()))
}

/// A package, and what "allow always" does for it.
struct Opened {
    package: Package,
    /// The file a per-module "allow always" answer is written to.
    answers: PathBuf,
    /// The name of the trust-store file that records what the person accepted of the package's request: the hash of an
    /// archive's bytes (a changed archive asks again) or of a directory's path.
    trust_name: String,
}

/// Reads the package at `path`. A directory keeps its per-module answers in its own `neoc.json`; an archive, which
/// cannot be changed, in the trust store.
fn open(path: &str) -> Result<Opened, String> {
    let location = Path::new(path);
    let unreadable = |e: &dyn std::fmt::Display| format!("{path}: {e}");
    if location.is_dir() {
        // the extensions `package.path`'s templates name, which are lower case
        #[allow(clippy::case_sensitive_file_extension_comparisons)]
        let package = Package::from_dir(location, &|file| {
            file.ends_with(".luau") || file.ends_with(".lua")
        })
        .map_err(|e| unreadable(&e))?;
        let home = std::fs::canonicalize(location).map_err(|e| unreadable(&e))?;
        let trust_name = format!(
            "{}.json",
            native::sha256_hex(home.to_string_lossy().as_bytes())
        );
        return Ok(Opened {
            package,
            answers: location.join(FILE_NAME),
            trust_name,
        });
    }
    let bytes = std::fs::read(location).map_err(|e| unreadable(&e))?;
    let trust_name = format!("{}.json", native::sha256_hex(&bytes));
    let answers = dirs::trust_store()?.join(&trust_name);
    Ok(Opened {
        package: Package::from_bytes(&bytes).map_err(|e| unreadable(&e))?,
        answers,
        trust_name,
    })
}

/// The modules the package asks for that nothing has granted yet: not accepted before, not given by a flag.
pub(crate) fn unanswered(
    requested: &[String],
    trusted: &[String],
    flags: &PermissionFlags,
) -> Vec<String> {
    if flags.allow_all {
        return Vec::new();
    }
    requested
        .iter()
        .filter(|module| {
            !trusted.contains(module) && !flags.allowed().any(|allowed| allowed == *module)
        })
        .cloned()
        .collect()
}

/// What the person decides about `requested`, the modules a package's `neoc.json` asks for: those to grant. Asked once,
/// at a terminal; "always" is kept in `trust`. "No" grants none (each is then asked about when it is required).
/// Without a terminal the package is refused, with the list and the way to allow it.
pub(crate) fn confirm(
    path: &str,
    requested: &[String],
    trust: &Path,
    flags: &PermissionFlags,
) -> Result<Vec<String>, Box<NeocError>> {
    let Some(mut prompter) = terminal_prompter(flags) else {
        let list = requested.join(", ");
        return Err(runtime_error(format!(
            "{path} asks to load {list}, and there is nobody to ask. Run it with --allow {}, or run it once at a terminal and accept",
            requested.join(",")
        )));
    };
    match prompter.ask_package(path, requested, trust) {
        Answer::No => Ok(Vec::new()),
        Answer::Once => Ok(requested.to_vec()),
        Answer::Always => {
            config::record(trust, requested)
                .map_err(|e| Box::new(NeocError::Config(e.to_string())))?;
            Ok(requested.to_vec())
        }
    }
}

/// Refuses a package that holds a native library, naming the first: a folder, `.zip` or `.tar.gz` carries none
/// (decision 041; NEOC-728 retired the `package.cpath` lookup that reached one), so a library in it would never load,
/// and saying so before anything runs is plainer than a `require` that fails later. What to do instead goes with it.
fn no_natives(path: &str, package: &Package) -> Result<(), Box<NeocError>> {
    match package.natives().first() {
        None => Ok(()),
        Some(native) => Err(runtime_error(format!(
            "{path} holds the native library {native}, and a package (a folder, .zip or .tar.gz) carries no native \
             libraries. Run the app's script from its folder instead (neoc run main.luau), with a .luaurc alias or a \
             relative path that reaches the library, or make one executable of it with neoc compile; an app's native \
             libraries will travel in its .app.ntar (NEOC-767)"
        ))),
    }
}

fn prepare(path: &str, flags: &PermissionFlags) -> Result<Launch, Box<NeocError>> {
    let Opened {
        package,
        answers,
        trust_name,
    } = open(path).map_err(runtime_error)?;
    no_natives(path, &package)?;
    // what `neoc.json` says about modules is read as it is for a project on disk
    let text = package.files().get(MANIFESTS[0]).map_or_else(
        || "{}".to_owned(),
        |bytes| String::from_utf8_lossy(bytes).into_owned(),
    );
    let config = Config::parse(Path::new(MANIFESTS[0]), &text)
        .map_err(|e| Box::new(NeocError::Config(format!("{path}: {e}"))))?;
    let manifest = package
        .manifest(&MANIFESTS[..1])
        .ok()
        .flatten()
        .unwrap_or_default();
    check_known(&config.allow, &format!("neoc.json in {path}"))?;
    check_flags(flags)?;
    // what the package asks for is a request: only what the person accepted (now or before) is granted
    let trust = dirs::trust_store().map(|store| store.join(&trust_name));
    let accepted_in = trust.as_ref().ok().cloned();
    let trusted = match &trust {
        Ok(file) if file.is_file() => {
            Config::load(file)
                .map_err(|e| Box::new(NeocError::Config(e.to_string())))?
                .allow
        }
        _ => Vec::new(),
    };
    let requested = unanswered(&config.allow, &trusted, flags);
    let accepted = if requested.is_empty() {
        Vec::new()
    } else {
        confirm(path, &requested, &trust.map_err(runtime_error)?, flags)?
    };
    let entry = Package::entry(&manifest);
    let source = package
        .read(&entry)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| {
            runtime_error(format!(
                "{path}: there is no {entry} (set \"main\" in neoc.json to name the entry)"
            ))
        })?;
    let dir = std::env::current_dir()
        .map_err(|e| runtime_error(format!("cannot read the working directory: {e}")))?;
    let allow = trusted
        .into_iter()
        .chain(accepted)
        .chain(flags.allowed().cloned());
    let policy =
        Arc::new(policy_for(flags, allow, dir, Some(answers)).with_acceptance(accepted_in));
    let package = Arc::new(package);
    let config = package_config(package.clone(), Some(policy));
    Ok(Launch {
        path: path.to_owned(),
        package,
        config,
        entry,
        source,
    })
}

impl Launch {
    async fn run(self, args: &[String]) {
        install_shutdown_handler();
        let engine = engine_with_args(&self.path, args, &self.config);
        let other = |chunk: &str| {
            self.package
                .read(chunk)
                .and_then(|bytes| String::from_utf8(bytes).ok())
        };
        // named for the entry's path in the package, as the chunk of a file is
        run_script(
            &engine,
            self.source.as_bytes(),
            &normalize(&self.entry),
            &other,
        )
        .await;
        drain_scheduler(&engine).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_is_a_directory_or_an_archive_and_a_bundle_is_a_script() {
        let dir = tempfile::tempdir().unwrap();
        assert!(is_package_path(&dir.path().to_string_lossy()));
        for path in ["app.zip", "APP.TAR.GZ", "app.tgz"] {
            assert!(is_package_path(path), "{path}");
        }
        assert!(!is_package_path("app.luau") && !is_package_path("app.lua"));
    }
}

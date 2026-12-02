//! `neoc bundle`, and `neoc run` of a package: a directory, a `.zip` or a `.tar.gz`.
//!
//! Reading a package, its limits and the bundle format are `neoc-package`'s. A package runs its entry (`main.luau`, or
//! `main` in its `neoc.json`) with `require` reading the package's files (`./` in `package.path` is its root), and the
//! modules its `neoc.json` allows granted. A native library inside it is written to a cache folder named for its hash
//! (`~/.cache/neoc/native/<sha256>/`) and goes through the same prompt as any native module. An "allow always" answer
//! is written to the package's own `neoc.json` when it is a directory; an archive cannot be changed, so the answer is
//! kept in the trust store (`~/.config/neoc/trust/<sha256 of the archive>.json`) and read on later runs of that archive.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Args;
use neoc_package::{MANIFESTS, Package, bundle};
use neoc_vm::PackageConfig;
use neoc_vm::resolve::{FsSource, ModuleSource, normalize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::config::{Config, FILE_NAME};
use crate::errors::NeocError;
use crate::host::{block_on_runtime, drain_scheduler, engine_with_args, install_shutdown_handler, package_config, report_error};
use crate::{PermissionFlags, check_known, dirs, native, policy_for, report_script_error};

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
        let cwd = std::env::current_dir().map_err(|e| format!("cannot read the working directory: {e}"))?;
        let config = Config::discover(&cwd).map_err(|e| e.to_string())?;
        Ok(Self { cwd, config })
    }

    /// The bundle of `entry` and every Luau file it requires, with the project's manifest in its header.
    pub fn bundle(&self, entry: &Path) -> Result<String, String> {
        // paths are in the working directory's namespace, as `neoc run` has them
        let entry = entry.strip_prefix(&self.cwd).unwrap_or(entry);
        let manifest = header_manifest(&self.cwd, self.config.as_ref())?;
        // the files that become modules are the ones a run here would find: by the `package.path` it would start with
        let path = PackageConfig::default().path();
        bundle::write(&entry.to_string_lossy(), &FsSource, &path, &manifest).map_err(|e| e.to_string())
    }
}

/// Writes the bundle of `args.entry` to `args.output`.
pub fn bundle(args: &Bundle) -> Result<PathBuf, String> {
    let text = Project::open()?.bundle(&args.entry)?;
    std::fs::write(&args.output, text).map_err(|e| format!("{}: {e}", args.output.display()))?;
    Ok(args.output.clone())
}

/// What the bundle's header carries: a `neocloud.json` beside the script (its `apis`, `vars`, `crons` ... are what NeoCloud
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
    block_on_runtime(async move { launch.run(&args).await });
}

/// A package ready to run: the engine's rules and the entry's source.
struct Launch {
    config: PackageConfig,
    entry: String,
    source: String,
}

fn runtime_error(message: impl std::fmt::Display) -> Box<NeocError> {
    Box::new(NeocError::Runtime(message.to_string()))
}

/// A package, and what "allow always" does for it.
struct Opened {
    package: Package,
    /// The file an "allow always" answer is written to.
    answers: PathBuf,
    /// The modules answered for good on an earlier run of the same archive.
    trusted: Vec<String>,
}

/// Reads the package at `path`. A directory keeps its answers in its own `neoc.json`; an archive in the trust store,
/// named for the hash of its bytes, so a changed archive is asked about again.
fn open(path: &str) -> Result<Opened, String> {
    let location = Path::new(path);
    let unreadable = |e: &dyn std::fmt::Display| format!("{path}: {e}");
    if location.is_dir() {
        let package = Package::from_dir(location, &|file| file.ends_with(".luau") || file.ends_with(".lua")).map_err(|e| unreadable(&e))?;
        return Ok(Opened { package, answers: location.join(FILE_NAME), trusted: Vec::new() });
    }
    let bytes = std::fs::read(location).map_err(|e| unreadable(&e))?;
    let answers = dirs::trust_store()?.join(format!("{:x}.json", Sha256::digest(&bytes)));
    let trusted = if answers.is_file() { Config::load(&answers).map_err(|e| e.to_string())?.allow } else { Vec::new() };
    Ok(Opened { package: Package::from_bytes(&bytes).map_err(|e| unreadable(&e))?, answers, trusted })
}

fn prepare(path: &str, flags: &PermissionFlags) -> Result<Launch, Box<NeocError>> {
    let Opened { package, answers, trusted } = open(path).map_err(runtime_error)?;
    // what `neoc.json` says about modules is read as it is for a project on disk
    let text = package.files().get(MANIFESTS[0]).map_or_else(|| "{}".to_owned(), |bytes| String::from_utf8_lossy(bytes).into_owned());
    let config = Config::parse(Path::new(MANIFESTS[0]), &text).map_err(|e| Box::new(NeocError::Config(format!("{path}: {e}"))))?;
    let manifest = package.manifest(&MANIFESTS[..1]).ok().flatten().unwrap_or_default();
    check_known(&config.allow, &format!("neoc.json in {path}"))?;
    check_known(&flags.allow, "--allow")?;
    let entry = Package::entry(&manifest);
    let source = package
        .read(&entry)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| runtime_error(format!("{path}: there is no {entry} (set \"main\" in neoc.json to name the entry)")))?;
    let libraries = package.natives().into_iter().filter_map(|file| package.files().get(file).map(|bytes| (file, bytes.as_slice())));
    let cpath = native::extract(libraries).map_err(runtime_error)?;
    let dir = std::env::current_dir().map_err(|e| runtime_error(format!("cannot read the working directory: {e}")))?;
    let allow = config.allow.iter().cloned().chain(trusted).chain(flags.allow.clone());
    let policy = Arc::new(policy_for(flags, allow, dir, Some(answers)));
    let config = PackageConfig { cpath_first: cpath, ..package_config(Arc::new(package), Some(policy)) };
    Ok(Launch { config, entry, source })
}

impl Launch {
    async fn run(self, args: &[String]) {
        install_shutdown_handler();
        let engine = engine_with_args(args, &self.config);
        // named for the entry's path in the package, as the chunk of a file is
        let loaded = neoc_vm::load_source(&engine, &self.source).set_name(normalize(&self.entry)).exec_async().await;
        if let Err(e) = loaded {
            report_script_error(&e, &self.source, &self.entry);
        }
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

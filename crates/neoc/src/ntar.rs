//! `neoc build`, and `neoc run` of a sealed app: `<name>-<version>-<target>.app.ntar[.gz]` (decision 041, design 009).
//!
//! The archive format, its canonical writer, its reader and the one check before an app runs are `neoc-package`'s
//! (`neoc_package::ntar`, shared with `NeoCloud`). This module is the command line around them:
//!
//! - **Build** reads the project (`loom.config.luau`, [`crate::manifest`]), gathers the files an app carries, resolves
//!   each target's native libraries from the project (this machine's) or from the files the developer passes, and hands
//!   `neoc_package::ntar::seal` the result. It runs no package manager, fetches nothing and never runs cargo.
//! - **Run** reads and checks the archive, asks the host whether the app may run here (target, ABI, built-in modules),
//!   settles the grants, unpacks the app once to a folder named for its digest and runs `ntar.json`'s entry from the
//!   app's own files. What the app requests (`allow`) is a request: the grants in force are what the trust store
//!   remembers for the digest, what the person accepts now and what the command line and `NEOC_ALLOW` give. The
//!   working directory's `neoc.json`, `.luaurc` and Luau files are never read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Args;
use neoc_native::DynamicLoader;
use neoc_package::ntar::{
    App, AppSpec, Catalog, Compression, Host, Kind, Label, NativeInput, NtarError, Provider,
    Refusal, Target, owner_of, path, require_app, seal,
};
use neoc_package::{MAX_ARCHIVE, MAX_ENTRIES, MAX_FILES};
use neoc_vm::PackageConfig;
use neoc_vm::mlua;
use neoc_vm::resolve::{ModuleSource, NativeLoader, normalize};

use crate::config::Config;
use crate::errors::NeocError;
use crate::host::{
    block_on_runtime, drain_scheduler, engine_with_args, fail, install_shutdown_handler,
    report_error, run_script,
};
use crate::manifest::{self, Manifest};
use crate::native::{CarriedSource, is_luau_config};
use crate::package::{confirm, unanswered};
use crate::{PermissionFlags, check_flags, check_known, dirs, policy_for};

/// The manifest file of a project.
const MANIFEST: &str = "loom.config.luau";
/// The installer's lock file: read to check the install is whole, never shipped.
const LOCK: &str = "loom.lock.luau";
/// Where the installer writes packages.
const PACKAGES: &str = "Packages";
/// The built-in modules that are deprecated: each use is a warning naming the package. None is yet.
const DEPRECATED: &[&str] = &[];
/// The extensions a native library has on any target.
const LIBRARY_EXTENSIONS: [&str; 3] = ["so", "dylib", "dll"];

/// What `neoc build` takes.
#[derive(Debug, Args)]
pub struct Build {
    /// The project folder (the working directory when not given).
    #[arg(long, value_name = "DIR")]
    project: Option<PathBuf>,
    /// Build only this target (repeatable, or comma-separated): `linux_x64`, `linux_arm64`, `macos_arm64` or
    /// `windows_x64`. By default every target the manifest names, or this machine's when it names none.
    #[arg(long = "target", value_name = "TARGET", value_delimiter = ',')]
    targets: Vec<String>,
    /// Where the archives go (`<project>/dist` when not given).
    #[arg(long, value_name = "DIR")]
    out: Option<PathBuf>,
    /// Compress each archive with gzip (`.app.ntar.gz`). It is the same app: its digest is of the tar.
    #[arg(long)]
    gzip: bool,
    /// A native library for a target, from a file: `<TARGET>:<PATH IN THE APP>=<FILE>`, for example
    /// `linux_arm64:native/simd_json.so=./simd_json-arm64.so`. It needs a `--sha256` for the same target and path.
    #[arg(long = "native", value_name = "TARGET:PATH=FILE")]
    natives: Vec<String>,
    /// The sha256 the developer gives for a native library: `<TARGET>:<PATH IN THE APP>=<HEX>`. The library is checked
    /// against it, whether it is the project's or one given with `--native`.
    #[arg(long = "sha256", value_name = "TARGET:PATH=HEX")]
    sums: Vec<String>,
}

/// An archive `neoc build` wrote.
#[derive(Debug)]
pub struct Built {
    /// Where it is.
    pub file: PathBuf,
    /// The sha256 of its tar: what a run's grants and unpacked folder are keyed by.
    pub digest: String,
}

/// `TARGET:PATH=VALUE`, split.
fn pinned(flag: &str, text: &str) -> Result<(Target, String, String), String> {
    let usage = format!("{flag} takes <TARGET>:<PATH IN THE APP>=<VALUE>, not '{text}'");
    let (target, rest) = text.split_once(':').ok_or_else(|| usage.clone())?;
    let (path, value) = rest.split_once('=').ok_or_else(|| usage.clone())?;
    let target =
        Target::parse(target).ok_or_else(|| format!("{flag}: '{target}' is not a target"))?;
    let path = path::clean(path).map_err(|e| format!("{flag}: the path {e}"))?;
    if value.is_empty() {
        return Err(usage);
    }
    Ok((target, path, value.to_owned()))
}

fn extension_of(file: &str) -> Option<String> {
    Path::new(file)
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
}

fn is_library(file: &str) -> bool {
    extension_of(file).is_some_and(|ext| LIBRARY_EXTENSIONS.contains(&ext.as_str()))
}

fn without_extension(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

/// Reads `file`, which may weigh at most `limit` bytes.
fn read_bounded(file: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let shown = file.display();
    let meta = std::fs::metadata(file).map_err(|e| format!("{shown}: {e}"))?;
    if meta.len() > limit as u64 {
        return Err(format!("{shown} is over {} MiB", limit / 1024 / 1024));
    }
    std::fs::read(file).map_err(|e| format!("{shown}: {e}"))
}

/// What the project holds that an app carries, and the native libraries among it.
struct Gathered {
    /// Everything but the libraries (path in the app → bytes).
    files: BTreeMap<String, Vec<u8>>,
    /// The libraries of the project (any target's by extension): the ones in the folder, this machine's.
    libraries: BTreeMap<String, Vec<u8>>,
}

/// Files an app never carries wherever they are: the installer's lock, the retired `neoc.json` (the request is in
/// `loom.config.luau`), editor litter. `neocloud.json`, which `NeoCloud` reads from the archive (its `resource_allowlist`,
/// `apis`, exports and identity), is carried exactly as written.
fn never_carried(name: &str) -> bool {
    matches!(
        name,
        LOCK | "neoc.json" | ".DS_Store" | "Thumbs.db"
    ) || name.starts_with("._")
        // an archive written beside the sources is never part of the next one
        || is_ntar_path(name)
}

/// Whether `file` ends in `.<extension>`, in any case.
fn has_extension(file: &str, extension: &str) -> bool {
    Path::new(file)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

/// Whether a file below `Packages/` is part of an installed package's Luau and types, as the app carries it: Luau,
/// Luau's configuration files and native libraries. Its tests are not code an app runs.
fn package_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    if is_luau_config(path) || is_library(path) {
        return true;
    }
    let luau = has_extension(name, "luau") || has_extension(name, "lua");
    let kind = Path::new(name)
        .file_stem()
        .and_then(|stem| Path::new(stem).extension())
        .map(std::ffi::OsStr::to_ascii_lowercase);
    let test = kind.is_some_and(|kind| kind == "test" || kind == "spec");
    luau && !test
}

/// The project's files in the app's namespace, in name order, within the archive's limits.
fn gather(
    root: &Path,
    skip: &Path,
    manifest: &Manifest,
    sources: &BTreeSet<String>,
) -> Result<Gathered, String> {
    let excluded: Vec<String> = manifest
        .exclude
        .iter()
        .map(|raw| path::clean(raw).map_err(|e| format!("neoc.exclude: {e}")))
        .collect::<Result<_, _>>()?;
    let mut found = Gathered {
        files: BTreeMap::new(),
        libraries: BTreeMap::new(),
    };
    let mut total = 0usize;
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((folder, prefix)) = stack.pop() {
        let mut entries = std::fs::read_dir(&folder)
            .map_err(|e| format!("{}: {e}", folder.display()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{}: {e}", folder.display()))?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name().into_string().map_err(|name| {
                format!(
                    "{}: a name that is not UTF-8 ({})",
                    folder.display(),
                    name.to_string_lossy()
                )
            })?;
            let here = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let location = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| format!("{}: {e}", location.display()))?;
            // a `--native` source inside the project is not a file of the app: it is not read, counted or checked here
            // (what it holds goes through the explicit input, and is validated as one)
            if excluded.contains(&here) || sources.contains(&here) || location == skip {
                continue;
            }
            if kind.is_symlink() {
                return Err(format!(
                    "{here} is a link: an app carries files, not links (remove it or list it in neoc.exclude)"
                ));
            }
            if kind.is_dir() {
                let hidden =
                    name.starts_with('.') || matches!(name.as_str(), "node_modules" | "__MACOSX");
                let build_output = prefix.is_empty() && matches!(name.as_str(), "target" | "dist");
                if !hidden && !build_output {
                    stack.push((location, here));
                }
                continue;
            }
            if !kind.is_file() || never_carried(&name) {
                continue;
            }
            // a hidden file is the developer's, except Luau's configuration
            if name.starts_with('.') && !is_luau_config(&here) {
                continue;
            }
            if here.starts_with(&format!("{PACKAGES}/")) && !package_file(&here) {
                continue;
            }
            let bytes = read_bounded(&location, MAX_FILES)?;
            total = total.saturating_add(bytes.len());
            if total > MAX_FILES || found.files.len() + found.libraries.len() >= MAX_ENTRIES {
                return Err(format!(
                    "the app is over its limits ({} MiB of files, {MAX_ENTRIES} entries): list what it does not need in \
                     neoc.exclude",
                    MAX_FILES / 1024 / 1024
                ));
            }
            let clean = path::clean(&here).map_err(|e| format!("{here}: {e}"))?;
            if is_library(&clean) {
                found.libraries.insert(clean, bytes);
            } else {
                found.files.insert(clean, bytes);
            }
        }
    }
    Ok(found)
}

/// Converts Luau's quoted JSON strings, comments and trailing commas to standard JSON.
fn relaxed_json(text: &str) -> String {
    let (mut out, mut chars) = (String::with_capacity(text.len()), text.chars().peekable());
    let mut quote = None;
    while let Some(c) = chars.next() {
        if let Some(delimiter) = quote {
            if c == delimiter {
                out.push('"');
                quote = None;
            } else if c == '\\' {
                if delimiter == '\'' && chars.peek() == Some(&'\'') {
                    out.extend(chars.next());
                } else {
                    out.push('\\');
                    out.extend(chars.next());
                }
            } else if c == '"' {
                out.push_str("\\\"");
            } else {
                out.push(c);
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"' | '\'', _) => {
                quote = Some(c);
                out.push('"');
            }
            ('/', Some('/')) => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut last = ' ';
                for next in chars.by_ref() {
                    if last == '*' && next == '/' {
                        break;
                    }
                    last = next;
                }
            }
            _ => out.push(c),
        }
    }
    // a comma before a closing bracket
    let mut cleaned = String::with_capacity(out.len());
    let mut pending: Option<usize> = None;
    let mut quoted = false;
    let mut escaped = false;
    for c in out.chars() {
        if quoted {
            cleaned.push(c);
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                quoted = true;
                pending = None;
                cleaned.push(c);
            }
            ',' => {
                pending = Some(cleaned.len());
                cleaned.push(c);
            }
            '}' | ']' => {
                if let Some(at) = pending.take() {
                    cleaned.replace_range(at..=at, " ");
                }
                cleaned.push(c);
            }
            c if c.is_whitespace() => cleaned.push(c),
            _ => {
                pending = None;
                cleaned.push(c);
            }
        }
    }
    cleaned
}

/// `path` as the app's namespace names it (relative to the project root), lexically: `None` when it leaves the project.
fn inside(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    let slashed = path.replace('\\', "/");
    for part in slashed.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Identify the JSON form after removing comments, including comments before the opening brace.
pub(crate) fn json_settings(file: &str, source: &str) -> Result<Option<serde_json::Value>, String> {
    if file != ".luaurc" {
        return Ok(None);
    }
    let json = relaxed_json(source);
    if !json.trim_start().starts_with('{') {
        return Ok(None);
    }
    serde_json::from_str(&json)
        .map(Some)
        .map_err(|e| format!("{file} is not valid JSON: {e}"))
}

/// The aliases of the app's `.luaurc` each lead to something the app carries.
fn check_aliases(
    files: &BTreeMap<String, Vec<u8>>,
    known: &BTreeSet<String>,
) -> Result<(), String> {
    let Some(text) = files.get(".luaurc") else {
        return Ok(());
    };
    let text = String::from_utf8_lossy(text);
    let rc = match json_settings(".luaurc", &text)? {
        Some(json) => json,
        None => crate::install::luau_settings(&text, ".luaurc")?,
    };
    let Some(aliases) = rc.get("aliases").and_then(serde_json::Value::as_object) else {
        return Ok(());
    };
    for (alias, target) in aliases {
        let Some(target) = target.as_str() else {
            return Err(format!(".luaurc: alias '{alias}' is not a path"));
        };
        let Some(inside) =
            inside(target).filter(|_| !target.starts_with('/') && !target.contains(':'))
        else {
            return Err(format!(
                ".luaurc: alias '{alias}' leads to {target}, which is outside the project: an app carries only its own files"
            ));
        };
        let reached = inside.is_empty()
            || known.iter().any(|file| {
                *file == inside
                    || file.starts_with(&format!("{inside}/"))
                    || without_extension(file) == inside
                    || ["luau", "lua"]
                        .iter()
                        .any(|ext| *file == format!("{inside}.{ext}"))
            });
        if !reached {
            return Err(format!(
                ".luaurc: alias '{alias}' leads to {target}, which is not in the project (run lute pkg install, or fetch \
                 the native library by the package's README: design 009, Developing)"
            ));
        }
    }
    Ok(())
}

/// What the installer wrote is whole: every folder `loom.lock.luau` names (direct and transitive), or, with no lock,
/// each direct dependency's `Packages/<name>@<rev>`.
fn check_install(root: &Path, manifest: &Manifest) -> Result<(), String> {
    let lock = root.join(LOCK);
    let mut folders: Vec<String> = if lock.is_file() {
        let text = read_bounded(&lock, 256 * 1024)?;
        manifest::lock_install_paths(&String::from_utf8_lossy(&text))?
    } else {
        Vec::new()
    };
    for (name, rev) in &manifest.dependencies {
        let folder = format!("{PACKAGES}/{name}@{rev}");
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    for folder in folders {
        let shown =
            inside(&folder).ok_or_else(|| format!("{LOCK}: {folder} is outside the project"))?;
        if !root.join(&shown).is_dir() {
            return Err(format!(
                "{shown} is not installed: run lute pkg install in the project, then build again"
            ));
        }
    }
    Ok(())
}

/// The native libraries of one target.
type Natives = Vec<NativeInput>;

/// Named installation uses a target-specific path. Conventional project libraries belong to the host.
fn library_target(file: &str, host: Option<Target>) -> Option<Target> {
    let mut parts = file.split('/');
    if let (Some("Packages"), Some(package), Some("native"), Some(target), Some(_), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) && package.contains('@')
        && let Some(installed) = Target::parse(target)
    {
        return Some(installed);
    }
    host
}

/// Every `--sha256` for `target` pins a library that is there: the project's or one given with `--native`.
fn check_pins(
    target: Target,
    project: &BTreeMap<String, Vec<u8>>,
    given: &BTreeMap<(Target, String), Vec<u8>>,
    sums: &BTreeMap<(Target, String), String>,
) -> Result<(), String> {
    for (for_target, file) in sums.keys() {
        let used = *for_target == target
            && (given.contains_key(&(target, file.clone())) || project.contains_key(file));
        if *for_target == target && !used {
            return Err(format!(
                "--sha256 {target}:{file}: there is no native library there, in the project or given with --native"
            ));
        }
    }
    Ok(())
}

/// The native libraries of one target: the project's, when this is the machine's target, and the files the developer
/// gave. A package with no binary for the target is a library with no bytes.
fn natives_for(
    target: Target,
    host: Option<Target>,
    project: &BTreeMap<String, Vec<u8>>,
    given: &BTreeMap<(Target, String), Vec<u8>>,
    sums: &BTreeMap<(Target, String), String>,
) -> Result<Natives, String> {
    let extension = target.library_extension();
    let mut inputs: BTreeMap<String, NativeInput> = BTreeMap::new();
    // every native module the app needs, for any target: the project's libraries and each file the developer gave. A
    // target needs all of them, so one given only for another target is missing here, not ignored.
    let mut required: BTreeMap<String, &str> = BTreeMap::new();
    for file in project
        .keys()
        .map(String::as_str)
        .chain(given.keys().map(|(_, file)| file.as_str()))
    {
        required
            .entry(without_extension(file).to_owned())
            .or_insert(file);
    }
    // libraries of the project with another platform's suffix (`fast.dll` on a Linux machine): never carried, since the
    // app would omit them at run time and an extensionless `require` would fail
    let mut wrong_suffix: Vec<&String> = Vec::new();
    let owner = |file: &str| match owner_of(file) {
        "app" => without_extension(file.rsplit('/').next().unwrap_or(file)).to_owned(),
        package => package.to_owned(),
    };
    let has = |key: &str| -> Vec<Target> {
        let mut has: BTreeSet<Target> = given
            .keys()
            .filter(|(_, file)| without_extension(file) == key)
            .map(|(target, _)| *target)
            .collect();
        has.extend(
            project
                .keys()
                .filter(|file| without_extension(file) == key)
                .filter_map(|file| library_target(file, host)),
        );
        has.into_iter().collect()
    };
    // the machine's own libraries are used as they are; on any other target none of the project's is (the fill below
    // names each as missing), and on Windows none ships at all
    for (file, bytes) in project
        .iter()
        .filter(|(file, _)| Some(target) == library_target(file, host) && target.supports_native())
    {
        if extension_of(file).as_deref() == Some(extension) {
            inputs.insert(
                without_extension(file).to_owned(),
                NativeInput {
                    owner: owner(file),
                    path: file.clone(),
                    library: Some(bytes.clone()),
                    sha256: sums.get(&(target, file.clone())).cloned(),
                    has: has(without_extension(file)),
                },
            );
        } else {
            wrong_suffix.push(file);
        }
    }
    for ((given_for, file), bytes) in given {
        if *given_for != target || !target.supports_native() {
            continue;
        }
        if extension_of(file).as_deref() != Some(extension) {
            return Err(format!(
                "--native {target}:{file}: a {target} library ends in .{extension}"
            ));
        }
        let key = without_extension(file).to_owned();
        let Some(sha256) = sums.get(&(target, file.clone())).cloned() else {
            return Err(format!(
                "--native {target}:{file}: give its sha256 with --sha256 {target}:{file}=<hex>"
            ));
        };
        inputs.insert(
            key.clone(),
            NativeInput {
                owner: owner(file),
                path: file.clone(),
                library: Some(bytes.clone()),
                sha256: Some(sha256),
                has: has(&key),
            },
        );
    }
    // a wrong-suffixed file is refused, unless a library of the right suffix for the same module is there (the project's
    // own or one given with `--native`), which replaces it: the mismatched copy is then left out of the app
    for file in wrong_suffix {
        if !inputs.contains_key(without_extension(file)) {
            return Err(format!(
                "{file}: a {target} library ends in .{extension}, not .{}: rename the file, or give the {target} library with --native",
                extension_of(file).unwrap_or_default()
            ));
        }
    }
    check_pins(target, project, given, sums)?;
    // a module this target has no library for is named, so the build refuses this target (and so writes nothing): the
    // sealer says there is no binary for it and which targets there are, or that Windows takes none
    for (key, sample) in &required {
        if !inputs.contains_key(key) {
            inputs.insert(
                key.clone(),
                NativeInput {
                    owner: owner(sample),
                    path: format!("{key}.{extension}"),
                    library: None,
                    sha256: None,
                    has: has(key),
                },
            );
        }
    }
    Ok(inputs.into_values().collect())
}

/// `--native` files and `--sha256` pins, by target and path in the app.
type Given = (
    BTreeMap<(Target, String), Vec<u8>>,
    BTreeMap<(Target, String), String>,
);

/// What the developer gave for other targets: each library's file and its sha256, both by target and path.
fn given_by_the_developer(args: &Build) -> Result<Given, String> {
    let mut given: BTreeMap<(Target, String), Vec<u8>> = BTreeMap::new();
    for flag in &args.natives {
        let (target, file, source) = pinned("--native", flag)?;
        let bytes = read_bounded(Path::new(&source), MAX_ARCHIVE)?;
        given.insert((target, file), bytes);
    }
    let mut sums: BTreeMap<(Target, String), String> = BTreeMap::new();
    for flag in &args.sums {
        let (target, file, hex) = pinned("--sha256", flag)?;
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!(
                "--sha256 {target}:{file}: '{hex}' is not 64 hexadecimal digits"
            ));
        }
        sums.insert((target, file), hex.to_ascii_lowercase());
    }
    Ok((given, sums))
}

/// The project paths (as the app names them) of the files the developer gave with `--native`, when they sit inside the
/// project: each is where a library comes *from*, not a file of the app, so it is never discovered as one (a Linux
/// library kept in `vendor/` is not a host library there, and not a second dependency of its own).
fn explicit_sources(args: &Build, root: &Path) -> BTreeSet<String> {
    args.natives
        .iter()
        .filter_map(|flag| {
            let (_, _, source) = pinned("--native", flag).ok()?;
            let inside = std::fs::canonicalize(source).ok()?;
            let relative = inside.strip_prefix(root).ok()?;
            path::clean(&relative.to_string_lossy()).ok()
        })
        .collect()
}

/// Builds the app for each target.
///
/// # Errors
/// Anything that stops a target's archive from being written, naming the package and the target; nothing is written
/// when any target is refused.
pub fn build(args: &Build) -> Result<Vec<Built>, String> {
    let root = match &args.project {
        Some(dir) => dir.clone(),
        None => std::env::current_dir()
            .map_err(|e| format!("cannot read the working directory: {e}"))?,
    };
    let root = std::fs::canonicalize(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    let text = read_bounded(&root.join(MANIFEST), 256 * 1024).map_err(|e| {
        format!("{e} (a project is a folder with a {MANIFEST}: neoc init creates one, and --project names another folder)")
    })?;
    let manifest = manifest::read(&String::from_utf8_lossy(&text))?;
    let release = env!("CARGO_PKG_VERSION");
    if manifest.runtime != release {
        return Err(format!(
            "{MANIFEST} targets neoc {}; this is neoc {release}: build with that release, or change neoc.runtime",
            manifest.runtime
        ));
    }
    let host = Target::current();
    let wanted = requested_targets(&manifest, &args.targets, host)?;

    let out = args.out.clone().unwrap_or_else(|| root.join("dist"));
    let out_abs = if out.is_absolute() {
        out.clone()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(&out)
    };
    let gathered = gather(&root, &out_abs, &manifest, &explicit_sources(args, &root))?;
    check_install(&root, &manifest)?;
    let entry = path::clean(&manifest.entry).map_err(|e| format!("neoc.entry {e}"))?;
    if !gathered.files.contains_key(&entry) {
        return Err(format!(
            "neoc.entry names {entry}, which is not in the project"
        ));
    }

    let (given, sums) = given_by_the_developer(args)?;

    let mut known: BTreeSet<String> = gathered
        .files
        .keys()
        .chain(gathered.libraries.keys())
        .cloned()
        .collect();
    known.extend(given.keys().map(|(_, file)| file.clone()));
    check_aliases(&gathered.files, &known)?;

    let deprecated: BTreeSet<String> = DEPRECATED
        .iter()
        .map(|module| (*module).to_owned())
        .collect();
    let mut sealed = Vec::new();
    let mut problems = Vec::new();
    for target in wanted {
        let natives = natives_for(target, host, &gathered.libraries, &given, &sums)?;
        let files: Vec<(String, Vec<u8>)> = gathered.files.clone().into_iter().collect();
        let spec = AppSpec {
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            target,
            runtime: manifest.runtime.clone(),
            abi: neoc_abi::ABI.to_owned(),
            entry: entry.clone(),
            allow: manifest.allow.clone(),
            files,
            natives,
            deprecated: deprecated.clone(),
            compression: if args.gzip {
                Compression::Gzip
            } else {
                Compression::None
            },
        };
        match seal(spec) {
            Ok(done) => sealed.push(done),
            Err(NtarError::Refused(refusal)) => problems.extend(refusal.problems),
            Err(other) => problems.push(format!("{target}: {other}")),
        }
    }
    if !problems.is_empty() {
        return Err(Refusal { problems }.to_string());
    }
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut built = Vec::new();
    for done in sealed {
        for warning in &done.warnings {
            eprintln!("warning: {warning}");
        }
        let file = out.join(&done.file_name);
        write_atomically(&file, &done.bytes)?;
        built.push(Built {
            file,
            digest: done.digest,
        });
    }
    Ok(built)
}

/// The targets to build: `--target` (each one the manifest names, when it names any), else the manifest's, else this
/// machine's.
fn requested_targets(
    manifest: &Manifest,
    flags: &[String],
    host: Option<Target>,
) -> Result<Vec<Target>, String> {
    let mut wanted: BTreeSet<Target> = BTreeSet::new();
    if flags.is_empty() {
        if manifest.targets.is_empty() {
            wanted.insert(host.ok_or("this machine is not a target an app is built for: name a target in neoc.targets or --target")?);
        } else {
            wanted.extend(manifest.targets.iter().copied());
        }
    }
    for name in flags {
        let target = Target::parse(name).ok_or_else(|| {
            let all: Vec<&str> = Target::ALL.iter().map(|target| target.as_str()).collect();
            format!("--target: '{name}' is not a target ({})", all.join(", "))
        })?;
        if !manifest.targets.is_empty() && !manifest.targets.contains(&target) {
            return Err(format!(
                "--target: {target} is not one of the targets {MANIFEST} names"
            ));
        }
        wanted.insert(target);
    }
    // in name order, as the archives are listed
    let mut wanted: Vec<Target> = wanted.into_iter().collect();
    wanted.sort_by_key(|target| target.as_str());
    Ok(wanted)
}

/// Writes `bytes` to `file` beside and renamed, so an interrupted build leaves no half archive.
fn write_atomically(file: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    let folder = file.parent().unwrap_or(Path::new("."));
    let error = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut partial = tempfile::Builder::new()
        .prefix(".neoc-build-")
        .tempfile_in(folder)
        .map_err(error)?;
    partial.write_all(bytes).map_err(error)?;
    partial.persist(file).map_err(|e| error(e.error))?;
    Ok(())
}

/// Whether `neoc run` is given an `.ntar` of either kind (or a file named like one that is neither).
pub fn is_ntar_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let lower = lower.strip_suffix(".gz").unwrap_or(&lower);
    has_extension(lower, "ntar")
}

/// Whether `require("@std/...")` of `name` finds exactly one module in the embedded library, as the resolver does
/// (`neoc-vm-core`'s `resolve`): `path.luau` or `path.lua`, none of them when the last segment is an explicit `init`,
/// else, when `path` is a folder, its `init.luau` or `init.lua`. Two candidates are ambiguous, which `require` refuses, so
/// they are not provided; a folder with no `init` is no module.
fn std_has(name: &str) -> bool {
    let Some(path) = name.strip_prefix("@std/").filter(|path| !path.is_empty()) else {
        return false;
    };
    let exists = |file: String| neoc_vm_lute::file("std", &file).is_some();
    let mut candidates = 0;
    if path.rsplit('/').next() != Some("init") {
        candidates += ["luau", "lua"]
            .iter()
            .filter(|extension| exists(format!("{path}.{extension}")))
            .count();
    }
    if neoc_vm_lute::is_dir("std", path) {
        candidates += ["luau", "lua"]
            .iter()
            .filter(|extension| exists(format!("{path}/init.{extension}")))
            .count();
    }
    candidates == 1
}

/// This runtime's own inventory, as a catalog: every `@neoc/*` module it links, every `@lute/*` module it links, and of
/// the `@std/*` modules the app names those the embedded library has. A module in none is refused by name.
fn catalog_for(label: &Label) -> Catalog {
    let mut modules: BTreeSet<String> = neoc_vm::modules::names().map(str::to_owned).collect();
    modules.extend(
        neoc_vm::lute::names()
            .into_iter()
            .map(neoc_vm::lute::grant_name),
    );
    modules.extend(
        label
            .builtins
            .keys()
            .filter(|module| std_has(&neoc_vm::modules::canonical(module)))
            .cloned(),
    );
    // only this runtime's own inventory: no claim is made about what another runtime offers
    Catalog::exact(vec![Provider::exact("neoc", modules)])
}

/// A `@neocloud/*` module is a platform module of `NeoCloud`, which this binary has no inventory of: the line says
/// that, instead of the shared host's "no runtime provides it", which would deny that `NeoCloud` has it.
fn neocloud_family(problem: &str) -> String {
    match problem.strip_suffix("which no runtime provides") {
        Some(start) if start.contains("needs @neocloud/") => {
            format!(
                "{start}which this runtime does not provide: `@neocloud/*` modules are `NeoCloud`'s platform modules"
            )
        }
        _ => problem.to_owned(),
    }
}

/// The one check before an app runs here, the shared one: this machine's target and ABI, and an exact catalog of the
/// built-in modules this runtime provides, so one that does not exist is refused by name before any code runs.
fn admit(app: &App) -> Result<(), String> {
    let target = Target::current().ok_or("this machine is not a target an app runs on")?;
    let catalog = catalog_for(app.label());
    let host = Host::with_catalog(
        "neoc",
        target,
        env!("CARGO_PKG_VERSION"),
        neoc_abi::ABI,
        catalog,
    );
    host.admit(app).map_err(|refusal| {
        let problems = refusal
            .problems
            .iter()
            .map(|problem| neocloud_family(problem))
            .collect();
        Refusal { problems }.to_string()
    })
}

/// A library of the app as this run extracted it.
struct Extracted {
    /// Where it is, exactly as the run wrote it: the one spelling that is ever opened.
    path: String,
    /// The sha256 `ntar.json` gives it.
    sha256: String,
}

/// Opens only the libraries this archive carried and the admission recorded: the regular files this run extracted, by
/// the sha256 `ntar.json` gives them. A path a script passes (`package.loadlib`, a `require` of a path) is only a
/// name to look the record up by: the record's own path is the one that is checked and the one that is handed on,
/// so the file that was verified is the file that is opened, whatever spelling asked (a climb, another separator).
/// Anything that is not recorded is refused, with no fallback to the path given. Whether the app may load one is the
/// policy's question (the grants), asked before this.
struct Guarded {
    inner: Box<dyn NativeLoader>,
    /// Each extracted library by the normalized path a script may spell it with.
    admitted: BTreeMap<String, Extracted>,
}

impl Guarded {
    /// The recorded path of the library `asked` names, once its file is a regular file with the recorded bytes.
    fn checked(&self, asked: &str) -> mlua::Result<&str> {
        let key = normalize(&asked.replace('\\', "/"));
        let Some(library) = self.admitted.get(&key) else {
            return Err(mlua::Error::runtime(format!(
                "{asked}: not a native library this app carries"
            )));
        };
        let path = library.path.as_str();
        let regular = std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
        let same = regular
            && std::fs::read(path)
                .is_ok_and(|bytes| neoc_package::ntar::sha256_hex(&bytes) == library.sha256);
        if same {
            Ok(path)
        } else {
            Err(mlua::Error::runtime(format!(
                "{asked}: is not the library this app was built with"
            )))
        }
    }
}

#[cfg(test)]
impl Guarded {
    /// Why `asked` is refused (test helper: the text of the error).
    fn admit_error(&self, asked: &str) -> String {
        self.checked(asked).err().map_or_default(|e| e.to_string())
    }
}

impl NativeLoader for Guarded {
    fn exists(&self, path: &str) -> bool {
        self.checked(path)
            .is_ok_and(|recorded| self.inner.exists(recorded))
    }

    fn open(
        &self,
        lua: &mlua::Lua,
        path: &str,
        symbol: &str,
    ) -> mlua::Result<Option<mlua::Function>> {
        let recorded = self.checked(path)?;
        self.inner.open(lua, recorded, symbol)
    }

    fn link(&self, path: &str) -> mlua::Result<()> {
        let recorded = self.checked(path)?;
        self.inner.link(recorded)
    }
}

/// Why an app did not start: a plain refusal (one line, or a list, as the design words it) or a diagnostic of the
/// runtime's own (a permission question that could not be asked, a configuration file).
enum Stop {
    Said(String),
    Neoc(Box<NeocError>),
}

impl From<Box<NeocError>> for Stop {
    fn from(error: Box<NeocError>) -> Self {
        Self::Neoc(error)
    }
}

fn said(message: impl std::fmt::Display) -> Stop {
    Stop::Said(message.to_string())
}

/// An app ready to run: the engine's rules and the entry's source.
struct Launch {
    path: String,
    source_files: Arc<CarriedSource>,
    config: PackageConfig,
    entry: String,
    text: String,
}

/// Runs the sealed app at `path`. Exits the process on failure, with nothing of the app having run when the failure is
/// a refusal.
pub fn run(path: &str, args: Vec<String>, flags: &PermissionFlags) {
    let launch = prepare(path, flags).unwrap_or_else(|stop| match stop {
        Stop::Said(message) => fail(&format!("error: {message}")),
        Stop::Neoc(error) => report_error(*error),
    });
    block_on_runtime("package", async move { launch.run(&args).await });
}

fn prepare(path: &str, flags: &PermissionFlags) -> Result<Launch, Stop> {
    let shown = |e: &dyn std::fmt::Display| said(format!("{path}: {e}"));
    require_app(
        Path::new(path)
            .file_name()
            .map_or(path, |name| name.to_str().unwrap_or(path)),
    )
    .map_err(|refusal| said(refusal.to_string()))?;
    debug_assert_eq!(Kind::of(path), Some(Kind::App));
    let bytes = read_bounded(Path::new(path), MAX_ARCHIVE).map_err(said)?;
    let app = App::from_bytes(&bytes).map_err(|e| shown(&e))?;
    admit(&app).map_err(said)?;
    let label = app.label().clone();
    check_known(&label.allow, &format!("ntar.json in {path}"))?;
    check_flags(flags)?;

    // what the app requests is a request: only what the person accepted (now or before) or the command line gave is granted
    let trust_file = dirs::trust_store().map(|store| store.join(format!("{}.json", app.digest())));
    let trusted = match &trust_file {
        Ok(file) if file.is_file() => {
            Config::load(file)
                .map_err(|e| Box::new(NeocError::Config(e.to_string())))?
                .allow
        }
        _ => Vec::new(),
    };
    let unanswered = unanswered(&label.allow, &trusted, flags);
    let accepted = if unanswered.is_empty() {
        Vec::new()
    } else {
        confirm(path, &unanswered, trust_file.as_ref().map_err(said)?, flags)?
    };

    // unpacked once, to a folder named for the digest: native libraries load from there
    let cache = dirs::app_cache().map_err(said)?;
    std::fs::create_dir_all(&cache).map_err(|e| said(format!("{}: {e}", cache.display())))?;
    let folder = cache.join(app.digest());
    app.unpack(&folder)
        .map_err(|e| said(format!("{}: {e}", folder.display())))?;
    let target = label.target;
    let libraries: BTreeMap<String, String> = app
        .files()
        .keys()
        .filter(|file| extension_of(file).as_deref() == Some(target.library_extension()))
        .map(|file| {
            (
                normalize(file),
                folder.join(file).to_string_lossy().into_owned(),
            )
        })
        .collect();
    // the only libraries the loader opens: these extracted files, each as `ntar.json` hashes it
    let admitted: BTreeMap<String, Extracted> = libraries
        .iter()
        .filter_map(|(archive_path, file)| {
            let sha256 = label.files.get(archive_path)?.clone();
            Some((
                normalize(&file.replace('\\', "/")),
                Extracted {
                    path: file.clone(),
                    sha256,
                },
            ))
        })
        .collect();
    let configuration: Vec<(String, Vec<u8>)> = app
        .files()
        .iter()
        .filter(|(file, _)| is_luau_config(file))
        .map(|(file, bytes)| (file.clone(), bytes.clone()))
        .collect();
    let text = app
        .files()
        .get(&label.entry)
        .and_then(|bytes| String::from_utf8(bytes.clone()).ok())
        .ok_or_else(|| {
            said(format!(
                "{path}: the entry {} is not Luau text",
                label.entry
            ))
        })?;
    // the app's own files are the only ones `require` reads, and the only configuration read: nothing of the working
    // directory, a `.luaurc` above the cache, or the source the app was built from
    let package = Arc::new(app.into_package());
    let source = Arc::new(CarriedSource::new(package, libraries).with_files(configuration));

    let dir = std::env::current_dir()
        .map_err(|e| said(format!("cannot read the working directory: {e}")))?;
    let accepted_in = trust_file.ok();
    let allow = trusted
        .into_iter()
        .chain(accepted)
        .chain(flags.allowed().cloned());
    let policy =
        Arc::new(policy_for(flags, allow, dir, accepted_in.clone()).with_acceptance(accepted_in));
    let config = PackageConfig::default()
        .reading(source.clone() as Arc<dyn ModuleSource>)
        .loading_native(Arc::new(Guarded {
            inner: Box::new(DynamicLoader::new()),
            admitted,
        }))
        .policed(policy);
    Ok(Launch {
        path: path.to_owned(),
        source_files: source,
        config,
        entry: label.entry,
        text,
    })
}

impl Launch {
    async fn run(self, args: &[String]) {
        install_shutdown_handler();
        let engine = engine_with_args(&self.path, args, &self.config);
        let other = |chunk: &str| {
            self.source_files
                .read(chunk)
                .and_then(|bytes| String::from_utf8(bytes).ok())
        };
        run_script(
            &engine,
            self.text.as_bytes(),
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
    fn an_ntar_is_named_by_its_extension_compressed_or_not() {
        for yes in [
            "a-1-linux_x64.app.ntar",
            "A.APP.NTAR.GZ",
            "x/y.lib.ntar",
            "p.ntar",
        ] {
            assert!(is_ntar_path(yes), "{yes}");
        }
        for no in ["a.tar.gz", "a.luau", "ntar", "a.ntar.zip"] {
            assert!(!is_ntar_path(no), "{no}");
        }
    }

    #[test]
    fn a_pinned_flag_is_a_target_a_path_and_a_value() {
        let (target, path, value) =
            pinned("--native", r"linux_arm64:native\simd.so=C:\libs\simd=1.so").unwrap();
        assert_eq!(
            (target, path.as_str(), value.as_str()),
            (Target::LinuxArm64, "native/simd.so", r"C:\libs\simd=1.so")
        );
        for bad in [
            "linux_x64",
            "linux_x64:a.so",
            "beos:a.so=x",
            "linux_x64:../a.so=x",
            "linux_x64:a.so=",
        ] {
            assert!(pinned("--native", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn luau_configuration_is_read_with_comments_and_trailing_commas() {
        let text =
            "{ // a comment\n \"aliases\": { \"a\": \"./x//y\", /* b */ \"b\": \"./z\", }, }";
        let value: serde_json::Value = serde_json::from_str(&relaxed_json(text)).unwrap();
        assert_eq!(value["aliases"]["a"], "./x//y");
        assert_eq!(value["aliases"]["b"], "./z");
    }

    #[test]
    fn an_alias_must_lead_into_the_app() {
        let files = BTreeMap::from([(
            ".luaurc".to_owned(),
            br#"{"aliases":{"p":"./Packages/p@v1","n":"./native/n"}}"#.to_vec(),
        )]);
        let mut known: BTreeSet<String> = ["Packages/p@v1/src/init.luau".to_owned()].into();
        let error = check_aliases(&files, &known).unwrap_err();
        assert!(
            error.contains("alias 'n'") && error.contains("not in the project"),
            "{error}"
        );
        known.insert("native/n.so".to_owned());
        assert!(check_aliases(&files, &known).is_ok());
        let outside = BTreeMap::from([(
            ".luaurc".to_owned(),
            br#"{"aliases":{"x":"../shared"}}"#.to_vec(),
        )]);
        assert!(
            check_aliases(&outside, &known)
                .unwrap_err()
                .contains("outside the project")
        );
        let absolute = BTreeMap::from([(
            ".luaurc".to_owned(),
            br#"{"aliases":{"x":"/opt/x"}}"#.to_vec(),
        )]);
        assert!(
            check_aliases(&absolute, &known)
                .unwrap_err()
                .contains("outside the project")
        );
    }

    /// A loader that records what it was asked to open instead of opening it.
    #[derive(Default)]
    struct Recording(std::sync::Mutex<Vec<String>>);

    /// What a guard is given to hand calls on to.
    struct Spy(Arc<Recording>);

    impl NativeLoader for Spy {
        fn exists(&self, path: &str) -> bool {
            self.0.0.lock().unwrap().push(format!("exists {path}"));
            true
        }

        fn open(
            &self,
            _: &mlua::Lua,
            path: &str,
            symbol: &str,
        ) -> mlua::Result<Option<mlua::Function>> {
            self.0
                .0
                .lock()
                .unwrap()
                .push(format!("open {path} {symbol}"));
            Ok(None)
        }

        fn link(&self, path: &str) -> mlua::Result<()> {
            self.0.0.lock().unwrap().push(format!("link {path}"));
            Ok(())
        }
    }

    fn guarded(library: &Path) -> (Guarded, Arc<Recording>) {
        let seen = Arc::new(Recording::default());
        let recorded = library.to_string_lossy().into_owned();
        let guard = Guarded {
            inner: Box::new(Spy(seen.clone())),
            admitted: BTreeMap::from([(
                normalize(&recorded.replace('\\', "/")),
                Extracted {
                    path: recorded,
                    sha256: neoc_package::ntar::sha256_hex(b"the admitted bytes"),
                },
            )]),
        };
        (guard, seen)
    }

    #[test]
    fn std_modules_are_those_the_resolver_would_load() {
        // files, a folder's `init` by the folder's name, and a deeper file
        for yes in ["@std/json", "@std/test", "@std/test/assert"] {
            assert!(std_has(yes), "{yes}");
        }
        // an explicit `init` is suppressed as a file candidate, as is a folder with no init, a missing file and a bare mount
        for no in [
            "@std/test/init",
            "@std/json/init",
            "@std/nonesuch",
            "@std/",
            "@std",
            "@batteries/base64",
            "@neoc/json",
        ] {
            assert!(!std_has(no), "{no}");
        }
    }

    #[test]
    fn the_loader_opens_the_very_path_it_checked_whatever_spelling_asked() {
        let dir = tempfile::tempdir().unwrap();
        let library = dir.path().join("fast.so");
        std::fs::write(&library, b"the admitted bytes").unwrap();
        let (guard, seen) = guarded(&library);
        let lua = mlua::Lua::new();
        let recorded = library.to_string_lossy().into_owned();
        let folder = dir.path().to_string_lossy().replace('\\', "/");
        // spelled as recorded, by a climb that comes back, with doubled separators
        for asked in [
            recorded.clone(),
            format!("{folder}/x/../fast.so"),
            format!("{folder}//fast.so"),
        ] {
            assert!(guard.exists(&asked));
            guard.open(&lua, &asked, "luaopen_fast").unwrap();
            guard.link(&asked).unwrap();
        }
        // each call reached the underlying loader with the recorded path, never the spelling it was asked with
        let calls = seen.0.lock().unwrap().clone();
        assert_eq!(calls.len(), 9);
        for call in &calls {
            assert!(call.split(' ').nth(1) == Some(recorded.as_str()), "{call}");
        }
    }

    #[test]
    fn the_loader_opens_only_the_regular_extracted_files_as_admitted() {
        let dir = tempfile::tempdir().unwrap();
        let library = dir.path().join("fast.so");
        std::fs::write(&library, b"the admitted bytes").unwrap();
        let other = dir.path().join("other.so");
        std::fs::write(&other, b"another file").unwrap();
        let named = |path: &Path| path.to_string_lossy().replace('\\', "/");
        let (guard, seen) = guarded(&library);
        let lua = mlua::Lua::new();
        // a file that is not admitted, by its path, a climb to it or a name nobody extracted: no fallback to the path given
        for path in [
            named(&other),
            format!("{}/../{}", named(dir.path()), "other.so"),
            "nothing.so".to_owned(),
            "/etc/hostname".to_owned(),
        ] {
            let message = guard.admit_error(&path);
            assert!(
                message.contains("not a native library this app carries"),
                "{path}: {message}"
            );
            assert!(!guard.exists(&path));
            assert!(guard.open(&lua, &path, "f").is_err() && guard.link(&path).is_err());
        }
        assert!(
            seen.0.lock().unwrap().is_empty(),
            "the underlying loader was never reached"
        );
        // the admitted path, with other bytes in it (changed since it was extracted): checked, so refused
        std::fs::write(&library, b"swapped").unwrap();
        let message = guard.admit_error(&library.to_string_lossy());
        assert!(
            message.contains("not the library this app was built with"),
            "{message}"
        );
        assert!(!guard.exists(&library.to_string_lossy()));
        assert!(guard.open(&lua, &library.to_string_lossy(), "f").is_err());
        assert!(seen.0.lock().unwrap().is_empty());
        // the admitted path as a link to a file with the admitted bytes is not a regular file
        #[cfg(unix)]
        {
            std::fs::remove_file(&library).unwrap();
            std::fs::write(&other, b"the admitted bytes").unwrap();
            std::os::unix::fs::symlink(&other, &library).unwrap();
            assert!(guard.link(&library.to_string_lossy()).is_err());
            assert!(seen.0.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn a_package_carries_its_luau_configuration_and_libraries_but_not_its_tests() {
        for yes in [
            "Packages/p@v1/src/init.luau",
            "Packages/p@v1/.luaurc",
            "Packages/p@v1/native/p.so",
            "Packages/p@v1/loom.config.luau",
        ] {
            assert!(package_file(yes), "{yes}");
        }
        for no in [
            "Packages/p@v1/src/a.test.luau",
            "Packages/p@v1/README.md",
            "Packages/p@v1/img/a.png",
            "Packages/p@v1/a.spec.lua",
        ] {
            assert!(!package_file(no), "{no}");
        }
    }
}

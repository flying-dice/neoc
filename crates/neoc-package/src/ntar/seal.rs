//! Writing a sealed app: the same inputs give the same bytes.

use super::target::{looks_native, unsupported};
use super::{
    LABEL, Label, NtarError, Refusal, Target, canonical, label::FORMAT, native_problem, owner_of, path,
    requires_of, sha256_hex,
};
use crate::{MAX_ARCHIVE, MAX_ENTRIES, MAX_FILES, MAX_PATH};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write as _,
};

/// The most a tar of an app may weigh, so that what is written is always read: the files, and per entry a 512-byte header,
/// the padding of its last block (up to 511), and for a path over 100 bytes a GNU long-name entry (a header and a block);
/// then the two blocks that end the tar.
pub(crate) const TAR_LIMIT: usize = MAX_FILES + MAX_ENTRIES * (512 + 511 + 1024) + 1024;

/// How the archive is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Compression {
    /// The tar as it is: `<name>-<version>-<target>.app.ntar`.
    #[default]
    None,
    /// The tar gzip-compressed with a fixed header: the same name with `.gz`. The app is the same app: its
    /// [`digest`](Sealed::digest) is of the tar.
    Gzip,
}

/// A native library a package brings for the target, as a project builder has resolved it.
#[derive(Debug, Clone)]
pub struct NativeInput {
    /// The package that brings it, as messages name it: `fast_hash@v0.1.0`.
    pub owner: String,
    /// Where it goes in the archive, where its alias points (`Packages/fast_hash@v0.1.0/fast_hash/native/fast_hash.so`).
    pub path: String,
    /// The library for this target; `None` when the package has none (the build is refused).
    pub library: Option<Vec<u8>>,
    /// The sha256 the developer gave for it, when there is one: another target's library is taken from a file or URL
    /// with one. The checksum of this machine's library, already in the project, is not asked for.
    pub sha256: Option<String>,
    /// The targets the package does have a binary for, for the message when it has none for this one.
    pub has: Vec<Target>,
}

/// An app, resolved: everything a build needs to write the archive for one target, and nothing about how it was found.
#[derive(Debug, Clone)]
pub struct AppSpec {
    /// From the project manifest.
    pub name: String,
    /// From the project manifest.
    pub version: String,
    /// The one target this archive is for.
    pub target: Target,
    /// The `NeoC` release the app targets.
    pub runtime: String,
    /// That release's native ABI (`neoc-module/1 luau/740 mlua/0.12.2`), which every native library must carry.
    pub abi: String,
    /// The script to run.
    pub entry: String,
    /// The grants the app requests.
    pub allow: Vec<String>,
    /// Every file but the native libraries: the app's, its `.luaurc`, each package's, `loom.config.luau`. A path is
    /// cleaned (`./lib\a.luau` is `lib/a.luau`) and may not leave the archive. A native library found here is checked
    /// like any other.
    pub files: Vec<(String, Vec<u8>)>,
    /// The native libraries of the packages, for this target.
    pub natives: Vec<NativeInput>,
    /// Built-in modules that are deprecated: each one the app uses is a warning naming who uses it.
    pub deprecated: BTreeSet<String>,
    /// How to write it.
    pub compression: Compression,
}

/// A written app.
#[derive(Debug, Clone)]
pub struct Sealed {
    /// `<name>-<version>-<target>.app.ntar`, with `.gz` when compressed.
    pub file_name: String,
    /// The archive.
    pub bytes: Vec<u8>,
    /// The sha256 of the tar (not of the `.gz`): what a run's grants and unpacked folder are keyed by.
    pub digest: String,
    /// What `ntar.json` says.
    pub label: Label,
    /// A deprecated built-in module is in use, or a `require` takes a computed name (`path:line`).
    pub warnings: Vec<String>,
}

fn gzip(tar: &[u8]) -> Result<Vec<u8>, NtarError> {
    // time 0, unknown operating system and one compression level: the header never depends on the machine
    let mut encoder = flate2::GzBuilder::new()
        .mtime(0)
        .operating_system(255)
        .write(Vec::new(), flate2::Compression::new(6));
    encoder.write_all(tar).and_then(|()| encoder.finish()).map_err(|e| NtarError::malformed(e.to_string()))
}

/// The tar of `files`, in name order, each a regular file with time 0, owner 0:0 and mode 0644.
pub(crate) fn encode_tar(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, std::io::Error> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, bytes) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_uid(0);
        header.set_gid(0);
        builder.append_data(&mut header, name, bytes.as_slice())?;
    }
    builder.into_inner()
}

/// The files against the crate's limits, counted the way the readers count them.
pub(crate) fn within_limits(files: &BTreeMap<String, Vec<u8>>) -> Result<(), NtarError> {
    let total = files
        .iter()
        .fold(0usize, |sum, (name, bytes)| sum.saturating_add(bytes.len()).saturating_add(name.len()));
    if total > MAX_FILES {
        return Err(NtarError::malformed(format!(
            "the app's files are over {} MiB",
            MAX_FILES / 1024 / 1024
        )));
    }
    path::conflicts(files.keys().map(String::as_str)).map_err(NtarError::Malformed)
}

/// Why a native library a package declares may not ship for `target`, or `None`.
fn declared_problem(native: &NativeInput, target: Target, runtime: &str, abi: &str) -> Option<String> {
    let owner = &native.owner;
    if !target.supports_native() {
        return Some(unsupported(owner));
    }
    let Some(library) = &native.library else {
        let has = native.has.iter().copied().map(Target::as_str).collect::<Vec<_>>();
        let has = if has.is_empty() { "none".to_owned() } else { has.join(", ") };
        return Some(format!("{owner} has no binary for {target} (it has: {has})"));
    };
    if native.sha256.as_ref().is_some_and(|pin| !pin.eq_ignore_ascii_case(&sha256_hex(library))) {
        return Some(format!("{owner} {target}: checksum does not match the sha256 given for it"));
    }
    native_problem(owner, target, runtime, abi, library)
}

/// Writes the app for one target, or refuses it, naming every package and the target at fault.
///
/// # Errors
/// [`NtarError::Malformed`] for input no archive could hold (a path outside the app, a repeated path, a missing entry,
/// a bad name); [`NtarError::Refused`] when a native library may not ship for the target: none for it, Windows, a
/// checksum that differs from the one given, another format, architecture or ABI, or a library outside the base.
pub fn seal(spec: AppSpec) -> Result<Sealed, NtarError> {
    let AppSpec {
        name,
        version,
        target,
        runtime,
        abi,
        entry,
        allow,
        files,
        natives,
        deprecated,
        compression,
    } = spec;
    let mut map: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut add = |raw: &str, bytes: Vec<u8>| -> Result<String, NtarError> {
        let clean = path::clean(raw).map_err(|e| NtarError::malformed(format!("a file's path {e}")))?;
        if clean == LABEL {
            return Err(NtarError::malformed(format!(
                "{LABEL} is the archive's own label: an app cannot hold a file of that name"
            )));
        }
        if map.insert(clean.clone(), bytes).is_some() {
            return Err(NtarError::malformed(format!("{clean}: given twice")));
        }
        Ok(clean)
    };
    for (raw, bytes) in files {
        add(&raw, bytes)?;
    }

    let mut problems = Vec::new();
    let mut declared = BTreeSet::new();
    for native in natives {
        if let Some(problem) = declared_problem(&native, target, &runtime, &abi) {
            problems.push(problem);
            continue;
        }
        declared.insert(add(&native.path, native.library.unwrap_or_default())?);
    }
    // a library in `files` is still a library: check it as the reader will
    for (file, bytes) in &map {
        if !declared.contains(file)
            && looks_native(file, bytes)
            && let Some(problem) = native_problem(owner_of(file), target, &runtime, &abi, bytes)
        {
            problems.push(problem);
        }
    }
    Refusal::of(problems)?;

    let mut allow = allow;
    allow.sort();
    allow.dedup();
    let requires = requires_of(map.iter().map(|(path, bytes)| (path.as_str(), bytes.as_slice())));
    let label = Label {
        format: FORMAT,
        name,
        version,
        target,
        runtime,
        abi,
        entry: path::clean(&entry).map_err(|e| NtarError::malformed(format!("the entry {e}")))?,
        allow,
        builtins: requires.builtins,
        files: map.iter().map(|(path, bytes)| (path.clone(), sha256_hex(bytes))).collect(),
    };
    label.validate()?;
    let deprecated: BTreeSet<String> = deprecated.iter().map(|module| canonical(module)).collect();
    let mut warnings: Vec<String> = label
        .builtins
        .iter()
        .filter(|(module, _)| deprecated.contains(*module))
        .map(|(module, users)| format!("{module} is deprecated; used by {}", users.join(", ")))
        .collect();
    warnings.extend(requires.computed.iter().map(|at| {
        format!("{at}: require of a computed name: the built-in it reaches is not listed in ntar.json, so the runtime's grants and catalog decide when it runs")
    }));
    if requires.computed_total > requires.computed.len() {
        warnings.push(format!(
            "and {} more requires of a computed name",
            requires.computed_total - requires.computed.len()
        ));
    }

    map.insert(LABEL.to_owned(), label.to_bytes());
    within_limits(&map)?;
    debug_assert!(map.keys().all(|path| path.len() <= MAX_PATH), "clean() bounds every path");
    let tar = encode_tar(&map).map_err(|e| NtarError::malformed(e.to_string()))?;
    if tar.len() > TAR_LIMIT {
        return Err(NtarError::malformed("the app's tar is over the limit"));
    }
    let digest = sha256_hex(&tar);
    let stem = format!("{}-{}-{target}.app.ntar", label.name, label.version);
    let (bytes, file_name) = match compression {
        Compression::None => (tar, stem),
        Compression::Gzip => (gzip(&tar)?, format!("{stem}.gz")),
    };
    if bytes.len() > MAX_ARCHIVE {
        return Err(NtarError::malformed(format!("the app is over {} MiB", MAX_ARCHIVE / 1024 / 1024)));
    }
    Ok(Sealed { file_name, bytes, digest, label, warnings })
}

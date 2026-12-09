//! `ntar.json`, the label of a sealed app.

use super::requires::{Call, scan};
use super::{NtarError, Target, path, target::is_abi};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The format version `ntar.json` records.
pub const FORMAT: u32 = 1;
/// The name of the label inside the archive. Reserved: an app cannot hold a file of this name.
pub const LABEL: &str = "ntar.json";
/// The names that start a built-in module: `@neoc/*` everywhere, `@neocloud/*` on `NeoCloud`, and the Lute surface
/// (`@lute/*`, `@std/*`). `@batteries` is Lute's own: an app's resolver does not reserve it, so it is whatever the app's
/// `.luaurc` makes it, never a built-in.
pub const BUILTIN_FAMILIES: &[&str] = &["@neoc/", "@neocloud/", "@lute/", "@std/"];

/// What an `.app.ntar` says about itself (design 009).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    /// [`FORMAT`].
    pub format: u32,
    /// The app's name, from its manifest.
    pub name: String,
    /// The app's version, from its manifest.
    pub version: String,
    /// The platform the app is built for.
    pub target: Target,
    /// The `NeoC` release the app targets.
    pub runtime: String,
    /// That release's native ABI.
    pub abi: String,
    /// The script to run.
    pub entry: String,
    /// The grants the app requests, sorted.
    pub allow: Vec<String>,
    /// Each built-in module the app or its packages require, with who requires it: `app` or `<package>@<rev>`.
    pub builtins: BTreeMap<String, Vec<String>>,
    /// The sha256 of every file but `ntar.json`.
    pub files: BTreeMap<String, String>,
}

fn word(what: &str, text: &str, allowed: impl Fn(char) -> bool) -> Result<(), NtarError> {
    if text.is_empty() || text.len() > 128 || !text.chars().all(allowed) || text.starts_with(['.', '-']) {
        return Err(NtarError::malformed(format!("{what} '{text}' is not a plain name")));
    }
    Ok(())
}

impl Label {
    /// The label as it is written: pretty JSON in field order, a newline at the end.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        // a struct of strings, numbers and maps of strings always serializes
        let mut json = serde_json::to_vec_pretty(self).unwrap_or_default();
        json.push(b'\n');
        json
    }

    /// The label in `bytes`, checked on its own (not against any files).
    ///
    /// # Errors
    /// It is not JSON of this shape, or a field is not valid.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, NtarError> {
        let label: Self = serde_json::from_slice(bytes)
            .map_err(|e| NtarError::malformed(format!("{LABEL} is not a valid label: {e}")))?;
        label.validate()?;
        Ok(label)
    }

    /// Checks the fields that need no files: the format, the names, the ABI, the entry, the grants and each path.
    pub(crate) fn validate(&self) -> Result<(), NtarError> {
        if self.format != FORMAT {
            return Err(NtarError::malformed(format!(
                "{LABEL} is format {}, this reads format {FORMAT}",
                self.format
            )));
        }
        word("the name", &self.name, |c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))?;
        word("the version", &self.version, |c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+')
        })?;
        word("the runtime", &self.runtime, |c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+')
        })?;
        if !is_abi(&self.abi) {
            return Err(NtarError::malformed(format!(
                "the abi '{}' is not 'neoc-module/N luau/N mlua/V'",
                self.abi
            )));
        }
        if self.allow.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(NtarError::malformed("allow is not sorted without repeats"));
        }
        if let Some(bad) = self
            .allow
            .iter()
            .find(|g| g.is_empty() || g.len() > 128 || g.chars().any(|c| c.is_whitespace() || c.is_control()))
        {
            return Err(NtarError::malformed(format!("the grant '{bad}' is not a plain name")));
        }
        let entry = path::clean(&self.entry).map_err(|e| NtarError::malformed(format!("the entry {e}")))?;
        if entry != self.entry {
            return Err(NtarError::malformed(format!("the entry '{}' is not a clean path", self.entry)));
        }
        if !self.files.contains_key(&self.entry) {
            return Err(NtarError::malformed(format!(
                "the entry {} is not one of the app's files",
                self.entry
            )));
        }
        for (name, users) in &self.builtins {
            if !is_builtin(name)
                || canonical(name) != *name
                || users.is_empty()
                || users.windows(2).any(|pair| pair[0] >= pair[1])
            {
                return Err(NtarError::malformed(format!(
                    "builtins: '{name}' is not a built-in module with sorted users"
                )));
            }
        }
        for (file, hash) in &self.files {
            let clean = path::clean(file).map_err(|e| NtarError::malformed(format!("files: {e}")))?;
            if clean != *file || file == LABEL {
                return Err(NtarError::malformed(format!("files: '{file}' is not a clean path of the app")));
            }
            if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
                return Err(NtarError::malformed(format!(
                    "files: the sha256 of {file} is not 64 lowercase hex digits"
                )));
            }
        }
        path::conflicts(self.files.keys().map(String::as_str)).map_err(NtarError::Malformed)
    }
}

fn is_luau(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("luau") || ext.eq_ignore_ascii_case("lua"))
}

fn is_builtin(name: &str) -> bool {
    BUILTIN_FAMILIES.iter().any(|family| name.starts_with(family) && name.len() > family.len())
}

/// Who owns a file: `Packages/<name>@<rev>/…` is that package, anything else is `app`.
#[must_use]
pub fn owner_of(path: &str) -> &str {
    path.strip_prefix("Packages/")
        .and_then(|rest| rest.split('/').next())
        .filter(|owner| !owner.is_empty())
        .unwrap_or("app")
}

/// A required name as the runtime knows it: Luau takes an alias in any case, so `@NEOC/json` loads `@neoc/json`; the
/// alias is lower case and the module's own name keeps its case. A name that is no alias is as given.
#[must_use]
pub fn canonical(name: &str) -> String {
    match name.strip_prefix('@').and_then(|rest| rest.split_once('/')) {
        Some((alias, module)) => format!("@{}/{module}", alias.to_ascii_lowercase()),
        None => name.to_owned(),
    }
}

/// The most computed `require`s [`requires_of`] names; the rest are counted.
pub const MAX_REPORTED_COMPUTED: usize = 20;

/// What lexing the Luau files found: the built-in modules required by literal name with who requires each (the names
/// as the runtime canonicalises them), and where a `require` takes a computed name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Requires {
    /// Each built-in module with the owners (`app` or `<package>@<rev>`) that require it, sorted. Exact: never capped.
    pub builtins: BTreeMap<String, Vec<String>>,
    /// `path:line` of the first [`MAX_REPORTED_COMPUTED`] `require`s whose argument is not one string: no one can say
    /// which module they reach before the app runs. They are not refused: a runtime's grants and its own catalog decide
    /// when it runs.
    pub computed: Vec<String>,
    /// How many such `require`s there are in all, the ones in `computed` and the rest.
    pub computed_total: usize,
}

/// Scans the Luau files (`loom.config.luau` is a manifest, not code the app runs, so it is not read), giving
/// `computed` each `require` of a computed name as `(path, line)` and returning the built-in modules. No list of calls
/// is kept, and nothing is built for a computed name unless `computed` builds it.
pub(super) fn scan_files<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    mut computed: impl FnMut(&str, usize),
) -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (path, bytes) in files {
        if !is_luau(path) || path == "loom.config.luau" {
            continue;
        }
        scan(bytes, |call| match call {
            Call::Literal(name, _) => {
                // only a scoped name can be a built-in: leave the rest unexamined
                if !name.starts_with('@') {
                    return;
                }
                let name = canonical(&name);
                if is_builtin(&name) {
                    found.entry(name).or_default().insert(owner_of(path).to_owned());
                }
            }
            Call::Computed(line) => computed(path, line),
        });
    }
    found.into_iter().map(|(name, users)| (name, users.into_iter().collect())).collect()
}

/// Scans the Luau files for a build: the exact built-in inventory, and the first [`MAX_REPORTED_COMPUTED`] computed
/// `require`s named with the count of all of them.
#[must_use]
pub fn requires_of<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Requires {
    let mut computed = Vec::new();
    let mut computed_total = 0usize;
    let builtins = scan_files(files, |path, line| {
        computed_total += 1;
        if computed.len() < MAX_REPORTED_COMPUTED {
            computed.push(format!("{path}:{line}"));
        }
    });
    Requires { builtins, computed, computed_total }
}

/// The built-in modules the Luau files require by literal name, with who requires each. The same inventory as
/// [`requires_of`], for a reader that has no use for the computed ones: none is named, counted or allocated for.
#[must_use]
pub fn builtins_of<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> BTreeMap<String, Vec<String>> {
    scan_files(files, |_, _| {})
}

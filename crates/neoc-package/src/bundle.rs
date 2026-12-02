//! The bundle: a package as one `.luau` file that runs as it is.
//!
//! ```text
//! --[==[neoc-bundle 1
//! { "allow": ["lib:json"] }
//! ]==]
//! do
//! local __modules = {}
//! __modules["a.luau"] = function(...)
//! ... a module's source ...
//! end
//! package.preload["a"] = __modules["a.luau"]
//! end
//! ... the entry's source ...
//! ```
//!
//! The header comment holds the manifest (the contents of `neoc.json` or `neocloud.json`) for whoever reads the file
//! with [`header`]. Each module the entry requires, directly or through another, is an entry of `package.preload`, as
//! the Lua manual's §5.3 has it: which files those are is decided when the bundle is written, by searching the `path`
//! it is given (a `package.path`) over the [`ModuleSource`] for every literal `require` in a file. So inside a bundle
//! `require` is the engine's own: a module runs once, whoever requires it, and one that requires itself is an error.
//! A name that is not a Luau file there (a built-in `std:`/`lib:`/`vnd:` module, a native library, a name built at
//! run time) is left to the loaders the program has. Native libraries are never inside a bundle.

use crate::{PackageError, scan::literal_requires};
use neoc_vm_core::resolve::{ModuleSource, expand, normalize, not_a_file_name, templates};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;

/// The word after the comment's opening bracket.
pub const MAGIC: &str = "neoc-bundle";
/// The format's version, after [`MAGIC`].
pub const VERSION: u32 = 1;

/// A string as a Luau literal.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c if c.is_control() => {
                let _ = write!(out, "\\{:03}", c as u32 & 0xff);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The files reachable from `entry` as `(path, source)`, and the module names that reach each: for every literal
/// `require` of a bare name in a file, the first file `path`'s templates name for it.
type Reach = (BTreeMap<String, String>, BTreeMap<String, BTreeSet<String>>);

fn reach(entry: &str, source: &dyn ModuleSource, path: &str) -> Result<Reach, PackageError> {
    let (mut files, mut names) = (BTreeMap::new(), BTreeMap::<String, BTreeSet<String>>::new());
    let mut queue = VecDeque::from([entry.to_owned()]);
    let mut seen = BTreeSet::from([entry.to_owned()]);
    while let Some(file) = queue.pop_front() {
        let bytes = source.read(&file).ok_or_else(|| PackageError::new(format!("there is no {file}")))?;
        let text = String::from_utf8(bytes).map_err(|_| PackageError::new(format!("{file} is not UTF-8 text")))?;
        for name in literal_requires(&text).into_iter().filter(|name| !not_a_file_name(name)) {
            let found = templates(path).map(|template| normalize(&expand(template, &name))).find(|target| source.exists(target));
            if let Some(target) = found {
                if seen.insert(target.clone()) {
                    queue.push_back(target.clone());
                }
                names.entry(target).or_default().insert(name);
            }
        }
        files.insert(file, text);
    }
    Ok((files, names))
}

/// A bundle of `entry` and every Luau file it requires, found by `path` (a `package.path`) over `source`, carrying
/// `manifest` in its header.
///
/// # Errors
/// The entry (or a file it requires) is missing or not UTF-8 text.
pub fn write(entry: &str, source: &dyn ModuleSource, path: &str, manifest: &Map<String, Value>) -> Result<String, PackageError> {
    let entry = normalize(entry);
    let (files, names) = reach(&entry, source, path)?;
    let json = serde_json::to_string_pretty(manifest).map_err(|e| PackageError::new(e.to_string()))?;
    // a level of `=` the manifest does not close early
    let level = (0..=json.len()).map(|n| "=".repeat(n)).find(|level| !json.contains(&format!("]{level}]"))).unwrap_or_default();
    let mut out = format!("--[{level}[{MAGIC} {VERSION}\n{json}\n]{level}]\n");
    let modules: Vec<_> = files.iter().filter(|(file, _)| **file != entry).collect();
    if !modules.is_empty() {
        out.push_str("do\nlocal __modules = {}\n");
        for (file, text) in &modules {
            let _ = write!(out, "__modules[{}] = function(...)\n{text}\nend\n", quote(file));
            for name in names.get(*file).into_iter().flatten() {
                let _ = writeln!(out, "package.preload[{}] = __modules[{}]", quote(name), quote(file));
            }
        }
        out.push_str("end\n");
    }
    out.push_str(files.get(&entry).map_or("", String::as_str));
    Ok(out)
}

/// The manifest in a bundle's header: `None` when the text is not a bundle (a plain script).
///
/// # Errors
/// The text is a bundle whose header is not a JSON object, or is not closed.
pub fn header(text: &str) -> Option<Result<Map<String, Value>, PackageError>> {
    let rest = text.strip_prefix("--[")?;
    let level = rest.len() - rest.trim_start_matches('=').len();
    let rest = rest.get(level..)?.strip_prefix('[')?.strip_prefix(MAGIC)?;
    let (version, rest) = rest.split_once('\n')?;
    let close = format!("]{}]", "=".repeat(level));
    Some((|| {
        if version.trim() != VERSION.to_string() {
            return Err(PackageError::new(format!("a {MAGIC} of version{version}: this build reads version {VERSION}")));
        }
        let (json, _) = rest.split_once(&close).ok_or_else(|| PackageError::new("the bundle's header is not closed"))?;
        match serde_json::from_str(json) {
            Ok(Value::Object(manifest)) => Ok(manifest),
            _ => Err(PackageError::new("the bundle's header is not a JSON object")),
        }
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use neoc_vm_core::resolve::{DEFAULT_PATH, MemorySource};

    fn memory(files: &[(&str, &str)]) -> MemorySource {
        MemorySource::new(files.iter().map(|(p, s)| ((*p).to_owned(), s.as_bytes().to_vec())))
    }

    #[test]
    fn a_bundle_follows_literal_requires_and_leaves_built_ins_to_the_host() {
        let source = memory(&[
            ("main.luau", "local a = require('a')\nlocal j = require('lib:json')\nreturn a"),
            ("a.luau", "return require('sub.b')"),
            ("sub/b.luau", "return 1"),
            ("unused.luau", "return 2"),
        ]);
        let text = write("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap();
        assert!(text.contains("__modules[\"a.luau\"]") && text.contains("__modules[\"sub/b.luau\"]"), "{text}");
        assert!(!text.contains("unused") && !text.contains("preload[\"lib:json\"]"), "{text}");
        assert!(text.contains("package.preload[\"sub.b\"] = __modules[\"sub/b.luau\"]"), "{text}");
    }

    #[test]
    fn the_header_round_trips_and_a_plain_script_has_none() {
        let source = memory(&[("main.luau", "return 1")]);
        let manifest = serde_json::from_str::<Map<String, Value>>(r#"{"allow":["lib:json"],"note":"]]"}"#).unwrap();
        let text = write("main.luau", &source, DEFAULT_PATH, &manifest).unwrap();
        assert!(text.starts_with("--[=[neoc-bundle 1\n"), "{text}");
        assert_eq!(header(&text).unwrap().unwrap(), manifest);
        assert!(header("print('hi')").is_none());
        assert!(header("--[==[neoc-bundle 9\n{}\n]==]").unwrap().is_err());
        assert!(header("--[[neoc-bundle 1\n{}").unwrap().is_err());
    }

    #[test]
    fn a_missing_entry_is_named() {
        let error = write("main.luau", &memory(&[]), DEFAULT_PATH, &Map::new()).unwrap_err();
        assert_eq!(error.to_string(), "there is no main.luau");
    }

    #[test]
    fn quoting_escapes_what_a_literal_cannot_hold() {
        assert_eq!(quote("a\"b\\c\nd"), r#""a\"b\\c\nd""#);
    }
}

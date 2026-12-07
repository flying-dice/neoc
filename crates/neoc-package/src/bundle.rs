//! The bundle: a package as one `.luau` file that runs as it is.
//!
//! ```text
//! --[==[neoc-bundle 1
//! { "allow": ["@neoc/json"] }
//! ]==]
//! --[[neoc-chunk a.luau]]do local __module = function(...) ... a module's source ...
//! end
//! package.preload["a"] = __module
//! end
//! --[[neoc-chunk main.luau]]... the entry's source ...
//! ```
//!
//! Each file starts on the line of its marker, so [`chunks`] gives a host the pieces to run as chunks named for the
//! files, and an error says `a.luau:3` rather than a line of the whole text.
//!
//! The header comment holds the manifest (the contents of `neoc.json` or `neocloud.json`) for whoever reads the file
//! with [`header`]. Each module the entry requires, directly or through another, is an entry of `package.preload`, as
//! the Lua manual's §5.3 has it: which files those are is decided when the bundle is written, by searching the `path`
//! it is given (a `package.path`) over the [`ModuleSource`] for every literal `require` in a file. So inside a bundle
//! `require` is the engine's own: a module runs once, whoever requires it, and one that requires itself is an error.
//! A name that is not a Luau file there (a built-in `@neoc/*` module, a native library, a name built at
//! run time) is left to the loaders the program has. Native libraries are never inside a bundle.

use crate::{
    PackageError,
    scan::{computed_requires, literal_requires, package_path_assignments},
};
use neoc_vm_core::resolve::{ModuleSource, expand, normalize, not_a_file_name, templates};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;

/// The word after the comment's opening bracket.
pub(crate) const MAGIC: &str = "neoc-bundle";
/// What a marker line starts with, then the file's name and `]]`.
const CHUNK: &str = "--[[neoc-chunk ";
/// The format's version, after [`MAGIC`].
pub(crate) const VERSION: u32 = 1;

/// A string as a Luau literal.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            // every byte of the character's UTF-8, so the literal is the same string as the name (a C1 control,
            // U+0080 to U+009F, is two bytes; one escape of its code point was a different key)
            c if c.is_control() => {
                for byte in c.encode_utf8(&mut [0; 4]).bytes() {
                    let _ = write!(out, "\\{byte:03}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The files reachable from `entry` as `(path, source)`, and the module names that reach each: for every literal
/// `require` of a bare name in a file, the first file `path`'s templates name for it.
type Reach = (BTreeMap<String, String>, BTreeMap<String, BTreeSet<String>>, Vec<String>);

fn reach(entry: &str, source: &dyn ModuleSource, path: &str) -> Result<Reach, PackageError> {
    let (mut files, mut names, mut warnings) =
        (BTreeMap::new(), BTreeMap::<String, BTreeSet<String>>::new(), Vec::new());
    let mut queue = VecDeque::from([entry.to_owned()]);
    let mut seen = BTreeSet::from([entry.to_owned()]);
    while let Some(file) = queue.pop_front() {
        let bytes = source.read(&file).ok_or_else(|| PackageError::new(format!("there is no {file}")))?;
        let text =
            String::from_utf8(bytes).map_err(|_| PackageError::new(format!("{file} is not UTF-8 text")))?;
        for name in literal_requires(&text).into_iter().filter(|name| !not_a_file_name(name)) {
            let found = templates(path)
                .map(|template| normalize(&expand(template, &name)))
                .find(|target| source.exists(target));
            if let Some(target) = found {
                if seen.insert(target.clone()) {
                    queue.push_back(target.clone());
                }
                names.entry(target).or_default().insert(name);
            }
        }
        warnings.extend(computed_requires(&text).into_iter().map(|line| {
            format!("{file}:{line}: require with a computed name: that module can't be included in the bundle, and will be looked up at run time")
        }));
        warnings.extend(package_path_assignments(&text).into_iter().map(|line| {
            format!("{file}:{line}: package.path is assigned at run time: Luau files found only through it can't be included in the bundle")
        }));
        files.insert(file, text);
    }
    Ok((files, names, warnings))
}

/// A bundle's text, and what the writer could not follow.
#[derive(Debug)]
pub struct Built {
    pub text: String,
    /// One line for each `require` with a computed name (`file:line: ...`): the module it names is not in the bundle.
    pub warnings: Vec<String>,
}

/// A bundle of `entry` and every Luau file it requires, found by `path` (a `package.path`) over `source`, carrying
/// `manifest` in its header, with the warnings for the files it could not follow.
///
/// # Errors
/// The entry (or a file it requires) is missing or not UTF-8 text.
pub fn build(
    entry: &str,
    source: &dyn ModuleSource,
    path: &str,
    manifest: &Map<String, Value>,
) -> Result<Built, PackageError> {
    let entry = normalize(entry);
    let (files, names, warnings) = reach(&entry, source, path)?;
    let json = serde_json::to_string_pretty(manifest).map_err(|e| PackageError::new(e.to_string()))?;
    // a level of `=` the manifest does not close early
    let level = (0..=json.len())
        .map(|n| "=".repeat(n))
        .find(|level| !json.contains(&format!("]{level}]")))
        .unwrap_or_default();
    let mut out = format!("--[{level}[{MAGIC} {VERSION}\n{json}\n]{level}]\n");
    for (file, text) in files.iter().filter(|(file, _)| **file != entry) {
        // the source follows the marker's line, so its lines are the file's own
        let _ = write!(out, "{}do local __module = function(...) {text}\nend\n", marker(file));
        for name in names.get(file).into_iter().flatten() {
            let _ = writeln!(out, "package.preload[{}] = __module", quote(name));
        }
        out.push_str("end\n");
    }
    let _ = write!(out, "{}{}", marker(&entry), files.get(&entry).map_or("", String::as_str));
    Ok(Built { text: out, warnings })
}

/// The line that starts the chunk of `file`, a comment so a bundle is still a script that runs as it is.
fn marker(file: &str) -> String {
    format!("{CHUNK}{file}]]")
}

/// One file of a bundle, to run as a chunk named for it.
#[derive(Debug, PartialEq, Eq)]
pub struct Chunk<'a> {
    pub file: &'a str,
    /// The file's lines begin at the line of the marker, so an error's line is the file's own.
    pub text: &'a str,
}

/// The files of a bundle in the order they run, the entry last; empty when the text is not a bundle.
#[must_use]
pub fn chunks(text: &str) -> Vec<Chunk<'_>> {
    let at_line_start = |text: &str, at: usize| at == 0 || text[..at].ends_with('\n');
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.match_indices(CHUNK).map(|(at, _)| at).find(|at| at_line_start(rest, *at)) {
        let after = &rest[at + CHUNK.len()..];
        let Some(end) = after.find("]]") else { break };
        let body = &after[end + 2..];
        let next = body
            .match_indices(CHUNK)
            .map(|(at, _)| at)
            .find(|at| at_line_start(body, *at))
            .unwrap_or(body.len());
        found.push(Chunk { file: &after[..end], text: &body[..next] });
        rest = &body[next..];
    }
    found
}

/// The manifest in a bundle's header: `None` when the text is not a bundle (a plain script).
///
/// # Errors
/// The text is a bundle whose header is not a JSON object, or is not closed.
pub(crate) fn header(text: &str) -> Option<Result<Map<String, Value>, PackageError>> {
    let rest = text.strip_prefix("--[")?;
    let level = rest.len() - rest.trim_start_matches('=').len();
    let rest = rest.get(level..)?.strip_prefix('[')?.strip_prefix(MAGIC)?;
    let (version, rest) = rest.split_once('\n')?;
    let close = format!("]{}]", "=".repeat(level));
    Some((|| {
        if version.trim() != VERSION.to_string() {
            return Err(PackageError::new(format!(
                "a {MAGIC} of version{version}: this build reads version {VERSION}"
            )));
        }
        let (json, _) =
            rest.split_once(&close).ok_or_else(|| PackageError::new("the bundle's header is not closed"))?;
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
            ("main.luau", "local a = require('a')\nlocal j = require('@neoc/json')\nreturn a"),
            ("a.luau", "return require('sub.b')"),
            ("sub/b.luau", "return 1"),
            ("unused.luau", "return 2"),
        ]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let files: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(files, ["a.luau", "sub/b.luau", "main.luau"], "{text}");
        assert!(!text.contains("unused") && !text.contains("preload[\"@neoc/json\"]"), "{text}");
        assert!(text.contains("package.preload[\"sub.b\"] = __module"), "{text}");
    }

    #[test]
    fn a_chunk_keeps_its_files_line_numbers() {
        let source = memory(&[("main.luau", "local a = require('a')\nerror('x')"), ("a.luau", "\nreturn 1")]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let all = chunks(&text);
        assert_eq!(all.last().unwrap().text, "local a = require('a')\nerror('x')");
        assert!(all[0].text.starts_with("do local __module = function(...) \nreturn 1"), "{:?}", all[0]);
        assert!(chunks("print('hi')").is_empty());
    }

    #[test]
    fn the_header_round_trips_and_a_plain_script_has_none() {
        let source = memory(&[("main.luau", "return 1")]);
        let manifest =
            serde_json::from_str::<Map<String, Value>>(r#"{"allow":["@neoc/json"],"note":"]]"}"#).unwrap();
        let text = build("main.luau", &source, DEFAULT_PATH, &manifest).unwrap().text;
        assert!(text.starts_with("--[=[neoc-bundle 1\n"), "{text}");
        assert_eq!(header(&text).unwrap().unwrap(), manifest);
        assert!(header("print('hi')").is_none());
        assert!(header("--[==[neoc-bundle 9\n{}\n]==]").unwrap().is_err());
        assert!(header("--[[neoc-bundle 1\n{}").unwrap().is_err());
    }

    #[test]
    fn a_computed_require_is_a_warning_naming_the_file_and_line() {
        let source = memory(&[
            ("main.luau", "local a = require('a')\nlocal b = require('x' .. n)"),
            ("a.luau", "\n\nreturn require(name)"),
        ]);
        let built = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap();
        assert_eq!(built.warnings.len(), 2, "{:?}", built.warnings);
        for expected in ["a.luau:3:", "main.luau:2:", "can't be included", "looked up at run time"] {
            assert!(
                built.warnings.iter().any(|w| w.contains(expected)),
                "{expected} in {:?}",
                built.warnings
            );
        }
        let assigned = memory(&[("main.luau", "package.path = './x/?.luau;' .. package.path")]);
        let built = build("main.luau", &assigned, DEFAULT_PATH, &Map::new()).unwrap();
        assert!(
            built.warnings.iter().any(|w| w.starts_with("main.luau:1: package.path is assigned")),
            "{:?}",
            built.warnings
        );
        let plain = build("a.luau", &memory(&[("a.luau", "return 1")]), DEFAULT_PATH, &Map::new()).unwrap();
        assert!(plain.warnings.is_empty());
    }

    #[test]
    fn a_missing_entry_is_named() {
        let error = build("main.luau", &memory(&[]), DEFAULT_PATH, &Map::new()).unwrap_err();
        assert_eq!(error.to_string(), "there is no main.luau");
    }

    #[test]
    fn quoting_escapes_what_a_literal_cannot_hold() {
        assert_eq!(quote("a\"b\\c\nd"), r#""a\"b\\c\nd""#);
    }

    /// A name with a control character (C0, DEL or a two-byte C1 one) quotes to a literal Luau reads back as the same
    /// string, so `package.preload[...]` holds the module under the name `require` asks for.
    #[test]
    fn a_quoted_name_reads_back_as_the_same_string() {
        let lua = mlua::Lua::new();
        for name in ["plain", "tab\there", "del\u{7f}", "c1\u{85}name", "nel\u{9f}é"] {
            let back: mlua::LuaString = lua.load(format!("return {}", quote(name))).eval().unwrap();
            assert_eq!(back.as_bytes(), name.as_bytes(), "{name:?}");
        }
    }
}

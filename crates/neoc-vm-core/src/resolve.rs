//! What the loaders of [`package`](crate::package) share: where module files are read from, the search path
//! templates (Lua 5.1 manual §5.3) and the names a native library is opened by.
//!
//! A *path* is a `;`-separated list of templates, `?` in each is the module name with `.` turned into `/`, and the
//! first template that names a file wins. `package.path` names Luau files, `package.cpath` native libraries. Both
//! start from an environment variable (`LUA_PATH`, `LUA_CPATH`) or a default, and a script may change them at any time.
//!
//! Files are read through a [`ModuleSource`] (the file system, an archive, a map in memory), so the CLI, a compiled
//! executable and a hosted app search the same way, each in its own namespace: `./` is the working directory for
//! [`FsSource`], the package's root for a package, an app's root for an app. Loading a native library is not here: it
//! is a [`NativeLoader`] the embedder may supply (`neoc-native`), and a host that forbids native code supplies none.
//!
//! Paths are strings with `/` separators, normalised lexically ([`normalize`]).

use ::std::collections::HashMap;
use ::std::path::Path;

use mlua::{Function, Lua};

/// `package.path` when `LUA_PATH` is not set: Lua's default, with the file extensions Luau scripts have.
pub const DEFAULT_PATH: &str = "./?.luau;./?.lua;./?/init.luau;./?/init.lua";

/// `package.cpath` when `LUA_CPATH` is not set. (`./?.dll` is reserved: mlua's module mode is not available for Luau on
/// Windows.)
#[cfg(unix)]
pub const DEFAULT_CPATH: &str = "./?.so;./?.dylib";
#[cfg(not(unix))]
pub const DEFAULT_CPATH: &str = "./?.dll";

/// The reason given for a file found and then not read, when its source has no better one.
pub fn gone_or_unreadable() -> String {
    "it is gone or unreadable".to_owned()
}

/// Where module files are read from.
///
/// An implementation written before `read_or_why` was added needs no change: the method has a default.
/// `readable(path) -> bool`, which the `lute` branch carried for a while and neoc has never released, is gone (neoc is
/// prerelease and owes no compatibility, decision 036): a file that cannot be read is found by `exists` like any
/// other, and `require` then reports it with the reason `read_or_why` gives. To move to it, delete `readable` and, if
/// the source can say why a read fails, return that reason from `read_or_why`.
pub trait ModuleSource: Send + Sync {
    /// The bytes of the file at `path`, or `None` when there is no such file.
    fn read(&self, path: &str) -> Option<Vec<u8>>;

    /// Whether there is a file at `path`.
    fn exists(&self, path: &str) -> bool {
        self.read(path).is_some()
    }

    /// The bytes of the file at `path`, or why they cannot be had, worded as a person reads it after "could not read
    /// module": the operating system's own words for a file (`permission denied`). `require` asks this, not
    /// [`read`](Self::read), once it has found the file, so the message carries the error of the read itself. The
    /// default has no reason to give beyond that the file is gone or unreadable, so a source whose reads can fail in
    /// a way worth telling overrides it.
    ///
    /// # Errors
    ///
    /// The reason the file's bytes cannot be had.
    fn read_or_why(&self, path: &str) -> Result<Vec<u8>, String> {
        self.read(path).ok_or_else(gone_or_unreadable)
    }

    /// Whether there is a folder at `path` (`""` is the source's root). A source that cannot tell says no, so only a
    /// file is ever found in it by `require` by path.
    fn is_dir(&self, _path: &str) -> bool {
        false
    }
}

/// The file system: `path` is handed to the operating system as it is.
#[derive(Debug, Clone, Copy, Default)]
pub struct FsSource;

impl ModuleSource for FsSource {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        ::std::fs::read(path).ok()
    }

    fn exists(&self, path: &str) -> bool {
        Path::new(path).is_file()
    }

    fn read_or_why(&self, path: &str) -> Result<Vec<u8>, String> {
        ::std::fs::read(path).map_err(|error| reason(&error))
    }

    fn is_dir(&self, path: &str) -> bool {
        Path::new(if path.is_empty() { "." } else { path }).is_dir()
    }
}

/// An I/O error as a person reads it after "could not read module": the operating system's own words, lower case, with
/// the errno and the closing full stop left off (`Permission denied (os error 13)` is `permission denied`).
fn reason(error: &::std::io::Error) -> String {
    let text = error.to_string();
    let text = text.split(" (os error").next().unwrap_or(&text).trim_end_matches('.');
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_lowercase().chain(chars).collect())
}

/// Files held in memory, by normalised path: what an embedder that unpacks an archive or keeps a bundle in a
/// database offers.
#[derive(Debug, Clone, Default)]
pub struct MemorySource(HashMap<String, Vec<u8>>);

impl MemorySource {
    /// The files, keyed by path (normalised here).
    pub fn new(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        Self(files.into_iter().map(|(path, bytes)| (normalize(&path), bytes)).collect())
    }
}

impl ModuleSource for MemorySource {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(&normalize(path)).cloned()
    }

    fn is_dir(&self, path: &str) -> bool {
        is_folder_of(self.0.keys(), path)
    }
}

/// Whether `path` is a folder of a source holding the files `paths` (normalised): the root is when it holds any file.
pub fn is_folder_of<'a>(mut paths: impl Iterator<Item = &'a String>, path: &str) -> bool {
    let path = normalize(path);
    if path.is_empty() {
        return paths.next().is_some();
    }
    let prefix = format!("{path}/");
    paths.any(|file| file.starts_with(&prefix))
}

/// An embedder's loader of native libraries, behind `package.cpath` and `package.loadlib`.
pub trait NativeLoader: Send + Sync {
    /// Whether there is a library file at `path`.
    fn exists(&self, path: &str) -> bool;

    /// Opens the library at `path` and returns the C function `symbol` it exports, or `None` when it exports no such
    /// function. Loading the library is where an embedder checks that it may.
    ///
    /// # Errors
    /// The library cannot be opened, is not a compatible module, or may not be loaded.
    fn open(&self, lua: &Lua, path: &str, symbol: &str) -> mlua::Result<Option<Function>>;

    /// Links the library at `path` without calling anything in it (`package.loadlib(path, "*")`).
    ///
    /// # Errors
    /// As [`open`](Self::open).
    fn link(&self, path: &str) -> mlua::Result<()>;
}

/// `path` with `.` and `a/..` segments removed and repeated slashes collapsed. A `..` that has nothing to remove
/// stays, and a leading `/` stays.
#[must_use]
pub fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    if absolute { format!("/{joined}") } else { joined }
}

/// `path` as Lute names a file (Luau's `normalizePath`): normalised, and a relative path that does not climb starts
/// with `./` (`main.luau` and `lib/../main.luau` are `./main.luau`); an absolute path, or one that climbs (`../x`),
/// is left as it is normalised. A Windows network path keeps its root (`//server/share/a.luau`,
/// `\\server\share\a.luau`), as the file it names is opened from it. What an error, `debug.info` and a stack trace
/// call a script's files.
#[must_use]
pub fn lute_path(path: &str) -> String {
    for root in ["//", "\\\\"] {
        if let Some(rest) = path.strip_prefix(root).filter(|rest| !rest.starts_with(['/', '\\'])) {
            return format!("{root}{}", normalize(rest));
        }
    }
    let normalized = normalize(path);
    let absolute = normalized.starts_with('/') || normalized.as_bytes().get(1) == Some(&b':');
    if absolute || normalized == ".." || normalized.starts_with("../") {
        normalized
    } else {
        format!("./{normalized}")
    }
}

/// The initial `package.path` / `package.cpath`: the environment variable's value when it is set, with every `;;` in it
/// replaced by `default` (manual §5.3), else `default`.
#[must_use]
pub fn initial_path(variable: Option<&str>, default: &str) -> String {
    variable.map_or_else(|| default.to_owned(), |value| value.replace(";;", &format!(";{default};")))
}

/// The non-empty templates of a `;`-separated path.
pub fn templates(path: &str) -> impl Iterator<Item = &str> {
    path.split(';').filter(|template| !template.is_empty())
}

/// The file `template` names for the module `name`: every `?` is the name with `.` turned into `/`.
#[must_use]
pub fn expand(template: &str, name: &str) -> String {
    template.replace('?', &name.replace('.', "/"))
}

/// Whether `name` cannot be looked up as a file: it is empty, or has a path separator or NUL. A module name is dotted
/// identifiers (`a.b` is `a/b`), never a path; `:` is left to the runtime's own namespaces (`lib:json`), which are
/// preloaded and never files.
#[must_use]
pub fn not_a_file_name(name: &str) -> bool {
    name.is_empty() || name.contains(['/', '\\', '\0', ':'])
}

/// The `luaopen_` function a native library of module `name` exports, by Lua's rules: dots become underscores, and
/// everything up to and including the first `-` is dropped (`v2-my.lib` opens `luaopen_my_lib`).
#[must_use]
pub fn luaopen_symbol(name: &str) -> String {
    let name = name.split_once('-').map_or(name, |(_, rest)| rest);
    format!("luaopen_{}", name.replace('.', "_"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that is read gives its bytes; one that cannot be opened gives the operating system's reason; one that
    /// opens and then fails to read (a folder, on Unix) gives the reason of the read itself, not of a second open.
    #[test]
    fn a_file_that_cannot_be_read_is_given_the_operating_systems_reason() {
        let dir = std::env::temp_dir().join(format!("neoc-read-or-why-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("x.luau");
        std::fs::write(&file, "return 1").unwrap();
        let path = |p: &::std::path::Path| p.to_string_lossy().into_owned();
        assert_eq!(FsSource.read_or_why(&path(&file)), Ok(b"return 1".to_vec()));
        let missing = FsSource.read_or_why(&path(&dir.join("missing.luau"))).unwrap_err();
        // the OS words vary by locale; what neoc owns is that a reason is given and the errno suffix is gone
        assert!(!missing.is_empty() && !missing.contains("os error"), "{missing}");
        // there, and failing in the read itself, after the open succeeded
        let folder = FsSource.read_or_why(&path(&dir)).unwrap_err();
        assert!(!folder.is_empty(), "{folder}");
        #[cfg(unix)]
        assert_eq!(folder, "is a directory");
        #[cfg(unix)]
        {
            use ::std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
            // root reads it anyway, and then there is no reason to give
            let denied = std::fs::File::open(&file).is_err();
            let read = FsSource.read_or_why(&path(&file));
            assert_eq!(read.is_err(), denied);
            assert_eq!(read.err().is_some_and(|reason| reason == "permission denied"), denied);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A source that gives no reason of its own gives its bytes, or says the file is gone or unreadable.
    #[test]
    fn a_source_with_no_reason_of_its_own_says_the_file_is_gone_or_unreadable() {
        let memory = MemorySource::new([("a.luau".to_owned(), b"x".to_vec())]);
        assert_eq!(memory.read_or_why("a.luau"), Ok(b"x".to_vec()));
        assert_eq!(memory.read_or_why("b.luau"), Err(gone_or_unreadable()));
    }

    /// An I/O error is worded as its operating system words it: the errno and the closing full stop are dropped and
    /// the first letter is lower case; an error with no operating system behind it is its own text.
    #[test]
    fn an_io_error_is_worded_as_a_reason() {
        use ::std::io::{Error, ErrorKind};
        assert_eq!(reason(&Error::from(ErrorKind::PermissionDenied)), "permission denied");
        assert_eq!(reason(&Error::other("Disk fell off.")), "disk fell off");
        assert_eq!(reason(&Error::other("")), "");
        #[cfg(unix)]
        assert_eq!(reason(&Error::from_raw_os_error(13)), "permission denied");
        #[cfg(unix)]
        assert!(reason(&Error::from_raw_os_error(5)).starts_with("input/output error"));
    }

    #[test]
    fn a_path_is_named_as_lute_names_a_file() {
        assert_eq!(lute_path("main.luau"), "./main.luau");
        assert_eq!(lute_path("./main.luau"), "./main.luau");
        assert_eq!(lute_path("lib/../sub/./a.luau"), "./sub/a.luau");
        assert_eq!(lute_path("../x/a.luau"), "../x/a.luau");
        assert_eq!(lute_path("/abs/./a.luau"), "/abs/a.luau");
        assert_eq!(lute_path("C:/x/a.luau"), "C:/x/a.luau");
        // a Windows network path keeps its root, written either way
        assert_eq!(lute_path("//server/share/./main.luau"), "//server/share/main.luau");
        assert_eq!(lute_path(r"\\server\share\main.luau"), r"\\server\share\main.luau");
        // three separators are no network root: the path is absolute
        assert_eq!(lute_path("///x/a.luau"), "/x/a.luau");
    }

    #[test]
    fn paths_are_normalised_lexically() {
        assert_eq!(normalize("./a//b/../c.luau"), "a/c.luau");
        assert_eq!(normalize("../x/./y"), "../x/y");
        assert_eq!(normalize("a/../../b"), "../b");
        assert_eq!(normalize("/a/../.."), "/");
    }

    #[test]
    fn a_template_names_the_file_with_dots_as_folders() {
        assert_eq!(expand("./?.luau", "util"), "./util.luau");
        assert_eq!(expand("./?/init.luau", "a.b"), "./a/b/init.luau");
        assert_eq!(expand("/opt/lib/?.so", "a.b"), "/opt/lib/a/b.so");
        assert_eq!(templates("a;;b;").collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn the_environment_value_keeps_its_own_templates_and_a_double_semicolon_stands_for_the_default() {
        assert_eq!(initial_path(None, "d"), "d");
        assert_eq!(initial_path(Some("x/?.luau"), "d"), "x/?.luau");
        assert_eq!(initial_path(Some("x;;y"), "d"), "x;d;y");
        assert_eq!(initial_path(Some(";;y"), "d"), ";d;y");
        assert_eq!(initial_path(Some("x;;"), "d"), "x;d;");
        assert_eq!(initial_path(Some(""), "d"), "");
    }

    #[test]
    fn names_are_dotted_and_never_paths() {
        assert!(!not_a_file_name("a.b"));
        for bad in ["", "a/b", "../a", "a\\b", "a:b"] {
            assert!(not_a_file_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_entry_point_follows_luas_rules() {
        assert_eq!(luaopen_symbol("my_lib"), "luaopen_my_lib");
        assert_eq!(luaopen_symbol("a.b"), "luaopen_a_b");
        assert_eq!(luaopen_symbol("v2-my.lib"), "luaopen_my_lib");
        assert_eq!(luaopen_symbol("a-b-c"), "luaopen_b-c");
    }
}

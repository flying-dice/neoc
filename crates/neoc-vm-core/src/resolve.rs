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

/// Where module files are read from.
pub trait ModuleSource: Send + Sync {
    /// The bytes of the file at `path`, or `None` when there is no such file.
    fn read(&self, path: &str) -> Option<Vec<u8>>;

    /// Whether there is a file at `path`.
    fn exists(&self, path: &str) -> bool {
        self.read(path).is_some()
    }

    /// Why the file at `path`, which is there, cannot be read, in the operating system's words (`permission denied`);
    /// `None` when it can be, or the source has no reason to give.
    fn unreadable(&self, _path: &str) -> Option<String> {
        None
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

    fn unreadable(&self, path: &str) -> Option<String> {
        // only asked of a regular file (`require` finds no other), so opening it never waits for a writer
        ::std::fs::File::open(path).err().map(|error| error.kind().to_string())
    }

    fn is_dir(&self, path: &str) -> bool {
        Path::new(if path.is_empty() { "." } else { path }).is_dir()
    }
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

    /// A file that cannot be opened is unreadable for the reason the operating system gives; one that opens, and a
    /// source with no reason to give, are not.
    #[test]
    fn an_unreadable_file_is_given_the_operating_systems_reason() {
        let dir = std::env::temp_dir().join(format!("neoc-unreadable-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("x.luau");
        std::fs::write(&file, "return 1").unwrap();
        let path = |p: &::std::path::Path| p.to_string_lossy().into_owned();
        assert_eq!(FsSource.unreadable(&path(&file)), None);
        assert_eq!(
            FsSource.unreadable(&path(&dir.join("missing.luau"))).as_deref(),
            Some("entity not found")
        );
        #[cfg(unix)]
        {
            use ::std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
            // root reads it anyway
            let expected = std::fs::File::open(&file).is_err().then(|| "permission denied".to_owned());
            assert_eq!(FsSource.unreadable(&path(&file)), expected);
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(MemorySource::new([("a.luau".to_owned(), b"x".to_vec())]).unreadable("a.luau"), None);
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

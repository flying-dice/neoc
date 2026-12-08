//! What the loaders of [`package`](crate::package) share: where module files are read from, the search path
//! templates (Lua 5.1 manual §5.3) and the names a native library is opened by.
//!
//! A *path* is a `;`-separated list of templates, `?` in each is the module name with `.` turned into `/`, and the
//! first template that names a file wins. `package.path` names Luau files; it starts from `LUA_PATH` or a default, and a
//! script may change it at any time. A native library has no search path of neoc's: it is a module of require-by-string,
//! found where a `.luau` file would resolve (decision 033): there is no `package.cpath`, and `LUA_CPATH` is not read
//! (NEOC-728).
//!
//! Files are read through a [`ModuleSource`] (the file system, an archive, a map in memory), so the CLI, a compiled
//! executable and a hosted app search the same way, each in its own namespace: `./` is the working directory for
//! [`FsSource`], the package's root for a package, an app's root for an app. Loading a native library is not here: it
//! is a [`NativeLoader`] the embedder may supply (`neoc-native`), and a host that forbids native code supplies none.
//!
//! Paths are strings with `/` separators, normalised lexically ([`normalize`]) as the source's [`PathStyle`] reads
//! them: whether `\` separates, and what a leading `//` is, depend on the system the files are on, not on the string.

use ::std::collections::HashMap;
use ::std::path::Path;

use mlua::{Function, Lua};

/// `package.path` when `LUA_PATH` is not set: Lua's default, with the file extensions Luau scripts have.
pub const DEFAULT_PATH: &str = "./?.luau;./?.lua;./?/init.luau;./?/init.lua";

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

    /// At most `cap` bytes of the file at `path`, or `None` when there is no such file. A file longer than `cap` gives its
    /// first `cap` bytes, so a caller that asks for one byte more than it allows sees the limit passed, and a source that
    /// reads from a medium (the file system) never holds more than that in memory. The default reads the whole file,
    /// which a source whose files are already in memory has done.
    fn read_capped(&self, path: &str, cap: usize) -> Option<Vec<u8>> {
        self.read(path).map(|mut bytes| {
            bytes.truncate(cap);
            bytes
        })
    }

    /// Whether `path` is inside the folder the source is the files of. A source that is its own set of names (files in
    /// memory, an archive) holds nothing else; the file system's is the working directory, resolved: a link that leads
    /// out of it is not inside, and a link that stays in is.
    fn contained(&self, _path: &str) -> bool {
        true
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

    /// The file of the file system the native loader opens for the native library at `path` of this source
    /// (`<name>.so`, `<name>.dylib`), found by `require` of a path or an alias (decision 033); `None` where the source
    /// holds no library there. The native loader opens files of the file system, so the file system's own source
    /// answers with the path itself, and a source of its own names (an archive, files in memory) answers only for a
    /// library it carries and has put on the file system (a compiled executable's, extracted to neoc's cache): never with a path
    /// of the working directory, which would reach a library the source does not hold. The default is the path itself
    /// for a source that still answers the former [`finds_libraries`](Self::finds_libraries) with yes, and none
    /// otherwise.
    fn library_file(&self, path: &str) -> Option<String> {
        #[allow(deprecated)]
        self.finds_libraries().then(|| path.to_owned())
    }

    /// Whether a native library at a path of this source may be found by `require` of a path or an alias, at that path
    /// on the file system. Read only by the default [`library_file`](Self::library_file), so a source written before
    /// it keeps working.
    #[deprecated(note = "implement `library_file`, which names the file to open")]
    fn finds_libraries(&self) -> bool {
        false
    }

    /// How the source reads a path: which characters separate its parts, and what a leading `//` is. A source of its
    /// own `/`-separated names (an archive, files in memory) is [`PathStyle::Posix`], the default; the file system is
    /// the style of the system the program runs on ([`PathStyle::NATIVE`]).
    fn path_style(&self) -> PathStyle {
        PathStyle::Posix
    }
}

/// How a source reads a path, which resolving a module, keying it and finding a root go by. What a file is called
/// ([`lute_path`]) does not: Lute names a file the same way on every system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathStyle {
    /// Linux and macOS, and a source of its own names: only `/` separates, so `\` is a character of a name (`a\b.luau`
    /// is one file, beside the folder `a`), and `//opt/x` is `/opt/x`.
    Posix,
    /// Windows: `\` separates as `/` does (`a\b.luau` is `a/b.luau`), `//server/share` (`\\server\share`) is a network
    /// root that `..` does not climb above, and `/` is the current drive's root.
    Windows,
}

impl PathStyle {
    /// The style of the system this program runs on.
    pub const NATIVE: Self = if cfg!(windows) { Self::Windows } else { Self::Posix };

    /// `path` [normalised](normalize) as this style reads it, so that one file has one path: on Windows written with
    /// `/` for every separator, its root kept against `..`, a drive's (`C:/`) as a network share's
    /// ([`normalize_rooted`]).
    #[must_use]
    pub fn normalize(self, path: &str) -> String {
        match self {
            Self::Posix => normalize(path),
            Self::Windows => {
                let path = path.replace('\\', "/");
                match drive_root(&path) {
                    // `C:` before the rest, which starts with the `/` that `normalize` keeps
                    Some(_) => format!("{}{}", &path[..2], normalize(&path[2..])),
                    None => normalize_rooted(&path),
                }
            }
        }
    }

    /// `path` normalised as Lute resolves a requiring chunk's name or an alias's path: with `\` for a separator on
    /// every system (Luau's `normalizePath`, through `FileVfs::doReset`), then as this style reads it, so a leading
    /// `//` is a network root only on Windows.
    #[must_use]
    pub fn lute_normalize(self, path: &str) -> String {
        self.normalize(&path.replace('\\', "/"))
    }

    /// The root `path` (normalised) is below, when it is absolute: `/`, and on Windows also a drive's (`C:/`) and a
    /// network share's (`//server/share`, or `//server` alone). `None` for a relative path, which is below the
    /// source's own root. A path cannot climb above its root, and the root is the parent of the folders in it.
    #[must_use]
    pub fn root(self, path: &str) -> Option<&str> {
        match self {
            Self::Windows => network_root(path).map(|(root, _)| root).or_else(|| drive_root(path)),
            Self::Posix => None,
        }
        .or_else(|| path.starts_with('/').then_some("/"))
    }

    /// `path` (normalised) and `name` joined ([`child`]), normalised.
    #[must_use]
    pub fn join(self, path: &str, name: &str) -> String {
        self.normalize(&child(path, name))
    }
}

/// `name` below `path`, as Luau's navigator steps into a child (Lute's `ModulePath::toChild`): appended after one `/`,
/// neither split nor normalised, so a `\` in `name` stays in its one component on every system and a `..` after it
/// removes it whole. A path that ends with its separator (a root: `/`, `C:/`) is given no other, so `/` and `tools`
/// are `/tools`, not the network path `//tools`.
#[must_use]
pub fn child(path: &str, name: &str) -> String {
    match path {
        "" => name.to_owned(),
        root if root.ends_with('/') => format!("{root}{name}"),
        path => format!("{path}/{name}"),
    }
}

/// The Windows drive root (`C:/`) that `path`, written with `/`, starts with.
fn drive_root(path: &str) -> Option<&str> {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/';
    drive.then(|| &path[..3])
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

    fn contained(&self, path: &str) -> bool {
        let Ok(root) = ::std::fs::canonicalize(".") else { return false };
        ::std::fs::canonicalize(if path.is_empty() { "." } else { path })
            .is_ok_and(|real| real.starts_with(root))
    }

    fn read_capped(&self, path: &str, cap: usize) -> Option<Vec<u8>> {
        let opened = ::std::fs::File::open(path).ok()?;
        let size = opened
            .metadata()
            .ok()
            .map_or(0, |metadata| usize::try_from(metadata.len()).unwrap_or(usize::MAX));
        // never allocate for more than will be read
        let mut bytes = Vec::with_capacity(size.min(cap));
        let mut limited = ::std::io::Read::take(opened, u64::try_from(cap).unwrap_or(u64::MAX));
        ::std::io::Read::read_to_end(&mut limited, &mut bytes).ok()?;
        Some(bytes)
    }

    fn library_file(&self, path: &str) -> Option<String> {
        Some(path.to_owned())
    }

    #[allow(deprecated)]
    fn finds_libraries(&self) -> bool {
        true
    }

    fn read_or_why(&self, path: &str) -> Result<Vec<u8>, String> {
        ::std::fs::read(path).map_err(|error| reason(&error))
    }

    fn is_dir(&self, path: &str) -> bool {
        Path::new(if path.is_empty() { "." } else { path }).is_dir()
    }

    fn path_style(&self) -> PathStyle {
        PathStyle::NATIVE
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

/// Whether `path` is a folder of a source holding the files `paths` (normalised): the source's root is when it holds
/// any file, and `/` when it holds a file by an absolute name (an embedder's `/project/main.luau`).
pub fn is_folder_of<'a>(mut paths: impl Iterator<Item = &'a String>, path: &str) -> bool {
    let path = normalize(path);
    if path.is_empty() {
        return paths.next().is_some();
    }
    // a folder's files start with its name and one separator, which the root `/` already ends with
    let prefix = if path.ends_with('/') { path } else { format!("{path}/") };
    paths.any(|file| file.starts_with(&prefix))
}

/// An embedder's loader of native libraries, behind `require` of an alias or a path and `package.loadlib`.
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

/// `path`, written with `/`, split after its Windows network root (`//server/share`), when it has one: two separators
/// then a name (three separators are an absolute path's), and the share after the server, when there is one.
#[must_use]
pub fn network_root(path: &str) -> Option<(&str, &str)> {
    let rest = path.strip_prefix("//").filter(|rest| !rest.starts_with('/'))?;
    let end = rest.match_indices('/').nth(1).map_or(rest.len(), |(at, _)| at);
    Some(path.split_at(2 + end))
}

/// `path` [normalised](normalize), with a Windows network root (`//server/share`) kept as it is: `..` does not climb
/// above the share, as Windows has it. Only `/` is a separator, so a `\` in a component stays in the file's name.
#[must_use]
pub fn normalize_rooted(path: &str) -> String {
    match network_root(path) {
        Some((root, rest)) => match normalize(&format!("/{rest}")).as_str() {
            "/" => root.to_owned(),
            rest => format!("{root}{rest}"),
        },
        None => normalize(path),
    }
}

/// `path` [normalised](normalize_rooted) with `\` taken for a separator as `/` is, on every system, as Luau's
/// `normalizePath` splits a path (`splitPath` splits at either, and the parts are joined with `/`): `C:\a\..\b.luau` is
/// `C:/b.luau`, and a network root is kept (`\\server\share\a` is `//server/share/a`). How a file is named
/// ([`lute_path`]) on every system; how a path is resolved depends on the source ([`PathStyle::lute_normalize`]).
#[must_use]
pub fn lute_normalize(path: &str) -> String {
    normalize_rooted(&path.replace('\\', "/"))
}

/// `path` as Lute names a file (Luau's `normalizePath`): [normalised as Lute normalises](lute_normalize), so every
/// separator is `/`, and a relative path that does not climb starts with `./` (`main.luau` and `lib/../main.luau` are
/// `./main.luau`); an absolute path, or one that climbs (`../x`), is left as it is normalised. A Windows network path
/// keeps its root (`//server/share/a.luau`, and `\\server\share\a.luau` is `//server/share/a.luau`), as the file it
/// names is opened from it. What an error, `debug.info` and a stack trace call a script's files.
#[must_use]
pub fn lute_path(path: &str) -> String {
    let normalized = lute_normalize(path);
    let absolute = normalized.starts_with('/') || normalized.as_bytes().get(1) == Some(&b':');
    if absolute || normalized == ".." || normalized.starts_with("../") {
        normalized
    } else {
        format!("./{normalized}")
    }
}

/// The initial `package.path`: the environment variable's value when it is set, with every `;;` in it replaced by
/// `default` (manual §5.3), else `default`.
#[must_use]
pub fn initial_path(variable: Option<&str>, default: &str) -> String {
    variable.map_or_else(|| default.to_owned(), |value| value.replace(";;", &format!(";{default};")))
}

/// The non-empty templates of a `;`-separated path.
pub fn templates(path: &str) -> impl Iterator<Item = &str> {
    path.split(';').filter(|template| !template.is_empty())
}

/// The extension of a native library on this platform, which `require` of a path or an alias looks for: `dylib` on
/// macOS, `dll` on Windows (reserved: no module loads there), `so` elsewhere. One, so a leftover library of another
/// system is never mistaken for a second candidate.
pub const NATIVE_EXTENSION: &str = if cfg!(target_os = "macos") {
    "dylib"
} else if cfg!(windows) {
    "dll"
} else {
    "so"
};

/// The file `template` names for the module `name`: every `?` is the name with `.` turned into `/`.
#[must_use]
pub fn expand(template: &str, name: &str) -> String {
    template.replace('?', &name.replace('.', "/"))
}

/// Whether `name` cannot be looked up as a file: it is empty, or has a path separator or NUL. A module name is dotted
/// identifiers (`a.b` is `a/b`), never a path; `:` is left to namespaced module names (`neocloud:http`), which are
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
    fn a_library_has_one_extension_on_this_platform() {
        let expected = if cfg!(target_os = "macos") {
            "dylib"
        } else if cfg!(windows) {
            "dll"
        } else {
            "so"
        };
        assert_eq!(NATIVE_EXTENSION, expected);
        assert!(!FsSource.exists("no/such/file") && FsSource.library_file("a.so").as_deref() == Some("a.so"));
        assert!(MemorySource::new(Vec::new()).library_file("a.so").is_none());
        #[allow(deprecated)]
        let answers = (FsSource.finds_libraries(), MemorySource::new(Vec::new()).finds_libraries());
        assert_eq!(answers, (true, false));
    }

    /// An embedder's source written before `library_file`, which said yes to `finds_libraries`, still has its
    /// libraries found at their own paths.
    #[test]
    fn a_source_that_finds_libraries_the_former_way_still_does() {
        struct Former;
        impl ModuleSource for Former {
            fn read(&self, _path: &str) -> Option<Vec<u8>> {
                None
            }
            fn exists(&self, _path: &str) -> bool {
                false
            }
            #[allow(deprecated)]
            fn finds_libraries(&self) -> bool {
                true
            }
        }
        assert_eq!(Former.library_file("lib/a.so").as_deref(), Some("lib/a.so"));
    }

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
        // a Windows network path keeps its root, written either way, with Lute's separators
        assert_eq!(lute_path("//server/share/./main.luau"), "//server/share/main.luau");
        assert_eq!(lute_path(r"\\server\share\main.luau"), "//server/share/main.luau");
        // three separators are no network root: the path is absolute
        assert_eq!(lute_path("///x/a.luau"), "/x/a.luau");
        assert_eq!(lute_path(r"\\\x\a.luau"), "/x/a.luau");
    }

    /// Every `\` is a separator, as Luau's `splitPath` has it on every system, and the name Lute gives is written
    /// with `/` (what Lute's `std/test` test expects of a Windows path: `path:gsub("\\", "/")`).
    #[test]
    fn a_backslash_is_a_separator_as_lute_has_it() {
        assert_eq!(
            lute_path(r"C:\Users\RUNNER~1\AppData\Local\Temp\nil_field_access_test.test.luau"),
            "C:/Users/RUNNER~1/AppData/Local/Temp/nil_field_access_test.test.luau"
        );
        assert_eq!(lute_path(r"C:\x\..\y\.\a.luau"), "C:/y/a.luau");
        assert_eq!(lute_path(r"lib\a.luau"), "./lib/a.luau");
        assert_eq!(lute_path(r"..\x\a.luau"), "../x/a.luau");
        assert_eq!(lute_path(r"\abs\a.luau"), "/abs/a.luau");
        assert_eq!(lute_path(r"C:/x\a.luau"), "C:/x/a.luau");
        assert_eq!(lute_normalize(r"C:\a\..\b.luau"), "C:/b.luau");
        assert_eq!(lute_normalize(r"\a\\b\.\c"), "/a/b/c");
        assert_eq!(lute_normalize("lib/a.luau"), "lib/a.luau");
    }

    /// A Windows network root (`\\server\share`) is kept through normalising, written `//server/share`, and `..` does
    /// not climb above the share, as Windows has it; three separators are an absolute path, not a network root.
    #[test]
    fn a_network_root_is_kept() {
        assert_eq!(lute_normalize(r"\\server\share\util"), "//server/share/util");
        assert_eq!(lute_normalize(r"\\server\share\a\..\.\b.luau"), "//server/share/b.luau");
        assert_eq!(lute_normalize("//server/share/../../x"), "//server/share/x");
        assert_eq!(lute_normalize("//server/share/.."), "//server/share");
        assert_eq!(lute_normalize("//server"), "//server");
        assert_eq!(lute_normalize("///server/share"), "/server/share");
        assert_eq!(normalize_rooted(r"//server/share/a\b/../c"), "//server/share/c");
        assert_eq!(normalize_rooted(r"lib/a\b"), r"lib/a\b");
        assert_eq!(lute_path(r"\\server\share\..\main.luau"), "//server/share/main.luau");
    }

    /// Where `\` is no separator (Linux, macOS, a source of its own names) it stays in a name, and `//x` is `/x`; on
    /// Windows `\` separates and `//server/share` is a root `..` stops at. Lute's normalising takes `\` for a separator
    /// everywhere, and the root is still the style's.
    #[test]
    fn a_path_is_normalised_as_its_style_reads_it() {
        use PathStyle::{Posix, Windows};
        assert_eq!(Posix.normalize(r"a\b/../c\d.luau"), r"c\d.luau");
        assert_eq!(Windows.normalize(r"a\b\..\c\d.luau"), "a/c/d.luau");
        assert_eq!(Posix.normalize("//opt/project/../x"), "/opt/x");
        assert_eq!(Windows.normalize("//server/share/../x"), "//server/share/x");
        assert_eq!(Posix.lute_normalize(r"\\server\share\..\x"), "/server/x");
        assert_eq!(Windows.lute_normalize(r"\\server\share\..\x"), "//server/share/x");
        assert_eq!(FsSource.path_style(), PathStyle::NATIVE);
        assert_eq!(PathStyle::NATIVE == Windows, cfg!(windows));
        assert_eq!(MemorySource::default().path_style(), Posix);
    }

    /// A join gives a root no second separator (`/` and `tools` are `/tools`, not the network path `//tools`), and
    /// normalises as the style reads paths.
    #[test]
    fn a_join_keeps_a_roots_one_separator() {
        use PathStyle::{Posix, Windows};
        for style in [Posix, Windows] {
            assert_eq!(style.join("/", "tools"), "/tools");
            assert_eq!(style.join("", "a.luau"), "a.luau");
            assert_eq!(style.join("lib", "a.luau"), "lib/a.luau");
            assert_eq!(
                style.join("//server/share", "a"),
                if style == Windows { "//server/share/a" } else { "/server/share/a" }
            );
        }
        assert_eq!(Posix.join("lib", r"a\b"), r"lib/a\b");
        assert_eq!(Windows.join("lib", r"a\b"), "lib/a/b");
        assert_eq!(Windows.join("C:/", "tools"), "C:/tools");
    }

    /// Files held by absolute names (an embedder's, an archive's) are below the folder `/`, whose files' names start
    /// with its one separator; a source of relative names has no `/`.
    #[test]
    fn the_root_is_a_folder_of_absolute_names() {
        let absolute = MemorySource::new([("/project/main.luau".to_owned(), b"x".to_vec())]);
        assert!(absolute.is_dir("/") && absolute.is_dir("/project") && absolute.is_dir(""));
        assert!(!absolute.is_dir("/main.luau") && !absolute.is_dir("/proj"));
        let relative = MemorySource::new([("project/main.luau".to_owned(), b"x".to_vec())]);
        assert!(!relative.is_dir("/") && relative.is_dir("project"));
    }

    /// A child is its component appended after one `/`, never split or normalised, as Luau's navigator steps into it:
    /// `a\b` stays one component, and `..` in it stays for the file system to read.
    #[test]
    fn a_child_is_appended_as_the_navigator_names_it() {
        assert_eq!(child("", "a"), "a");
        assert_eq!(child("lib", r"a\b"), r"lib/a\b");
        assert_eq!(child("lib", r"a\..\b"), r"lib/a\..\b");
        assert_eq!(child("/", "tools"), "/tools");
        assert_eq!(child("C:/", "tools"), "C:/tools");
        assert_eq!(child("//server/share", "a"), "//server/share/a");
    }

    /// An absolute path's root is `/`, and on Windows also a drive's (`C:/`) and a network share's; a relative path has
    /// none. On Windows `..` does not climb above a drive's root either.
    #[test]
    fn an_absolute_path_is_below_its_root() {
        use PathStyle::{Posix, Windows};
        for style in [Posix, Windows] {
            assert_eq!(style.root("/tools/x"), Some("/"), "{style:?}");
            assert_eq!(style.root("/"), Some("/"), "{style:?}");
            assert_eq!(style.root("tools/x"), None, "{style:?}");
            assert_eq!(style.root(""), None, "{style:?}");
        }
        assert_eq!(Windows.root("C:/tools"), Some("C:/"));
        assert_eq!(Windows.root("C:/"), Some("C:/"));
        assert_eq!(Windows.root("C:"), None);
        assert_eq!(Windows.root("C:x"), None);
        assert_eq!(Windows.root("//server/share/a"), Some("//server/share"));
        assert_eq!(Windows.root("//server"), Some("//server"));
        assert_eq!(Posix.root("C:/tools"), None);
        assert_eq!(Windows.normalize(r"C:\a\..\..\b"), "C:/b");
        assert_eq!(Windows.normalize(r"C:\"), "C:/");
        assert_eq!(Windows.normalize("C:/.."), "C:/");
        assert_eq!(Windows.lute_normalize(r"C:\x\.."), "C:/");
        assert_eq!(Posix.normalize("C:/.."), "");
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

#[cfg(test)]
mod read_capped_tests {
    use super::*;

    /// A file on disk is read no further than the cap, and a file that is not there is `None`; files in memory give
    /// the first `cap` bytes.
    #[test]
    fn a_capped_read_gives_no_more_than_the_cap() {
        let file = ::std::env::temp_dir().join(format!("neoc-read-capped-{}.txt", ::std::process::id()));
        ::std::fs::write(&file, b"0123456789").unwrap();
        let path = file.to_str().unwrap();
        assert_eq!(FsSource.read_capped(path, 4).unwrap(), b"0123");
        assert_eq!(FsSource.read_capped(path, 10).unwrap(), b"0123456789");
        assert_eq!(FsSource.read_capped(path, 99).unwrap(), b"0123456789");
        assert_eq!(FsSource.read_capped(path, 0).unwrap(), b"");
        ::std::fs::remove_file(&file).unwrap();
        assert!(FsSource.read_capped(path, 4).is_none());
        let memory = MemorySource::new([("a.luau".to_owned(), b"abcdef".to_vec())]);
        assert_eq!(memory.read_capped("a.luau", 3).unwrap(), b"abc");
        assert_eq!(memory.read_capped("a.luau", 9).unwrap(), b"abcdef");
        assert!(memory.read_capped("b.luau", 3).is_none());
        assert!(memory.contained("a.luau") && memory.contained("../x"));
    }
}

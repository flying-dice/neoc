//! `require` by path, as Luau's require-by-string has it and Lute runs it (decision 027 of neoc's requirements).
//!
//! Luau's own navigator (shipped by mlua) does the resolving: `./` and `../` against the requiring file, `@self`, and
//! aliases from `.luaurc` and `.config.luau`. [`LuteRequirer`] tells it what is where: the script's files come from
//! the engine's [`ModuleSource`], and Lute's own library is mounted at `@std` and `@batteries` from
//! [`neoc_vm_lute`], whatever a project's configuration says, as Lute reserves them.
//!
//! A name is a path when it starts with `./`, `../` or `@` ([`is_path`]); the runtime's other names (`std:fs`, a
//! native module) still go to the Lua 5.1 loaders of [`package`](crate::package).

use std::io;
use std::sync::Arc;

use mlua::luau::{NavigateError, Require};
use mlua::{Function, Lua};

use crate::engine::load_source;
use crate::resolve::{ModuleSource, normalize};

/// The extensions a module file may have, in Luau's order.
const EXTENSIONS: &[&str] = &["luau", "lua"];

/// The configuration files Luau reads aliases from, in the order they are looked for.
const CONFIGS: &[&str] = &[".luaurc", ".config.luau"];

/// Whether `name` is a path for Luau's require-by-string rather than a module name of the Lua 5.1 loaders.
#[must_use]
pub fn is_path(name: &str) -> bool {
    name.starts_with("./") || name.starts_with("../") || name.starts_with('@')
}

/// Where a path is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Root {
    /// The engine's module source: the script's own files.
    Source,
    /// Lute's embedded library, under one of its aliases.
    Mount(&'static str),
}

/// Luau's navigator's view of the files: where the requiring module or the folder being walked is, and the file it
/// resolves to.
pub struct LuteRequirer {
    source: Arc<dyn ModuleSource>,
    root: Root,
    /// The module or folder below the root, `/`-separated and normalised; `""` is the root.
    path: String,
    /// The file `path` resolves to, with its extension; `None` for a folder with no `init` file.
    resolved: Option<String>,
}

impl LuteRequirer {
    /// A requirer reading the script's files from `source`.
    #[must_use]
    pub fn new(source: Arc<dyn ModuleSource>) -> Self {
        Self { source, root: Root::Source, path: String::new(), resolved: None }
    }

    fn is_file(&self, root: Root, path: &str) -> bool {
        match root {
            Root::Source => self.source.exists(path),
            Root::Mount(mount) => neoc_vm_lute::file(mount, path).is_some(),
        }
    }

    fn is_dir(&self, root: Root, path: &str) -> bool {
        match root {
            Root::Source => self.source.is_dir(path),
            Root::Mount(mount) => neoc_vm_lute::is_dir(mount, path),
        }
    }

    fn read(&self, root: Root, path: &str) -> Option<Vec<u8>> {
        match root {
            Root::Source => self.source.read(path),
            Root::Mount(mount) => neoc_vm_lute::file(mount, path).map(String::into_bytes),
        }
    }

    /// The file a module path names: `path.luau` or `path.lua`, else `path/init.luau` or `path/init.lua`. A folder
    /// with neither is a step on the way (`Ok(None)`); two candidates are ambiguous.
    fn resolve(&self, root: Root, path: &str) -> Result<Option<String>, NavigateError> {
        let mut found = None;
        let is_init = path.rsplit('/').next() == Some("init");
        if !path.is_empty() && !is_init {
            for extension in EXTENSIONS {
                let candidate = format!("{path}.{extension}");
                if self.is_file(root, &candidate) && found.replace(candidate).is_some() {
                    return Err(NavigateError::Ambiguous);
                }
            }
        }
        if self.is_dir(root, path) {
            for extension in EXTENSIONS {
                let candidate = join(path, &format!("init.{extension}"));
                if self.is_file(root, &candidate) && found.replace(candidate).is_some() {
                    return Err(NavigateError::Ambiguous);
                }
            }
            if found.is_none() {
                return Ok(None);
            }
        }
        found.map(Some).ok_or(NavigateError::NotFound)
    }

    fn go(&mut self, root: Root, path: String) -> Result<(), NavigateError> {
        let resolved = self.resolve(root, &path)?;
        (self.root, self.path, self.resolved) = (root, path, resolved);
        Ok(())
    }

    /// The chunk name a module file runs under: its path for the script's files, as neoc names every file it loads,
    /// and `@std/...` / `@batteries/...` for Lute's.
    fn chunk_name(&self, file: &str) -> String {
        match self.root {
            Root::Source => file.to_owned(),
            Root::Mount(mount) => format!("@{mount}/{file}"),
        }
    }
}

/// `path` and `name` joined, normalised.
fn join(path: &str, name: &str) -> String {
    normalize(&if path.is_empty() { name.to_owned() } else { format!("{path}/{name}") })
}

/// A chunk name without a trailing `:<line>`.
fn without_line(chunk_name: &str) -> &str {
    match chunk_name.rsplit_once(':') {
        Some((path, line)) if line.parse::<u32>().is_ok() => path,
        _ => chunk_name,
    }
}

impl Require for LuteRequirer {
    fn is_require_allowed(&self, _chunk_name: &str) -> bool {
        true
    }

    fn reset(&mut self, chunk_name: &str) -> Result<(), NavigateError> {
        let chunk_name = without_line(chunk_name);
        if chunk_name.starts_with('=') {
            // A chunk with no file (`--eval`, a compiled script): it stands at the source's root.
            (self.root, self.path, self.resolved) = (Root::Source, "(chunk)".to_owned(), None);
            return Ok(());
        }
        let mounted =
            chunk_name.strip_prefix('@').and_then(|rest| rest.split_once('/')).and_then(|(alias, rest)| {
                neoc_vm_lute::MOUNTS
                    .iter()
                    .find(|mount| **mount == alias)
                    .map(|mount| (Root::Mount(mount), normalize(rest)))
            });
        let (root, path) =
            mounted.unwrap_or_else(|| (Root::Source, normalize(chunk_name.trim_start_matches('@'))));
        // A chunk's name is its file, extension included, which a module path never has; a chunk with no file behind
        // it (a script handed over as text) still stands where its name says.
        let resolved = match self.resolve(root, &path) {
            Err(NavigateError::NotFound) => self.is_file(root, &path).then(|| path.clone()),
            result => result?,
        };
        (self.root, self.path, self.resolved) = (root, path, resolved);
        Ok(())
    }

    fn jump_to_alias(&mut self, path: &str) -> Result<(), NavigateError> {
        self.go(Root::Source, normalize(path))
    }

    fn to_alias_override(&mut self, alias: &str) -> Result<(), NavigateError> {
        let alias = alias.to_ascii_lowercase();
        let mount =
            neoc_vm_lute::MOUNTS.iter().find(|mount| **mount == alias).ok_or(NavigateError::NotFound)?;
        self.go(Root::Mount(mount), String::new())
    }

    fn to_parent(&mut self) -> Result<(), NavigateError> {
        if self.path.is_empty() {
            // The root: Luau stops looking for configuration here, and a path cannot climb above it.
            return Err(NavigateError::NotFound);
        }
        let parent = self.path.rsplit_once('/').map_or_else(String::new, |(parent, _)| parent.to_owned());
        self.go(self.root, parent)
    }

    fn to_child(&mut self, name: &str) -> Result<(), NavigateError> {
        self.go(self.root, join(&self.path, name))
    }

    fn has_module(&self) -> bool {
        self.resolved.as_deref().is_some_and(|file| self.is_file(self.root, file))
    }

    fn cache_key(&self) -> String {
        self.chunk_name(self.resolved.as_deref().unwrap_or(&self.path))
    }

    fn has_config(&self) -> bool {
        self.root == Root::Source
            && self.is_dir(self.root, &self.path)
            && CONFIGS.iter().any(|config| self.is_file(self.root, &join(&self.path, config)))
    }

    fn config(&self) -> io::Result<Vec<u8>> {
        CONFIGS
            .iter()
            .find_map(|config| self.read(self.root, &join(&self.path, config)))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no configuration file"))
    }

    fn loader(&self, lua: &Lua) -> mlua::Result<Function> {
        let file = self.resolved.as_deref().unwrap_or(&self.path);
        let bytes = self.read(self.root, file).ok_or_else(|| {
            mlua::Error::runtime(format!("module file '{}' could not be read", self.chunk_name(file)))
        })?;
        load_source(lua, bytes.as_slice()).set_name(self.chunk_name(file)).into_function()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{LuteRequirer, is_path};
    use crate::resolve::MemorySource;

    fn run(files: &[(&str, &str)], script: &str) -> mlua::Result<String> {
        let lua = mlua::Lua::new();
        let source = MemorySource::new(
            files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())),
        );
        lua.globals().set("require", lua.create_require_function(LuteRequirer::new(Arc::new(source)))?)?;
        lua.load(script).set_name("main.luau").eval()
    }

    #[test]
    fn a_path_is_told_from_a_module_name() {
        assert!(is_path("./x") && is_path("../x") && is_path("@std/json"));
        assert!(!is_path("std:fs") && !is_path("a.b") && !is_path("x"));
    }

    #[test]
    fn neighbours_are_found_relative_to_the_requiring_file() {
        let files = [("lib/a.luau", "return require('./b') .. 'a'"), ("lib/b.luau", "return 'b'")];
        assert_eq!(run(&files, "return require('./lib/a')").ok().as_deref(), Some("ba"));
    }

    #[test]
    fn a_folder_with_an_init_file_is_a_module() {
        let files = [("pkg/init.luau", "return 'init'")];
        assert_eq!(run(&files, "return require('./pkg')").ok().as_deref(), Some("init"));
    }

    #[test]
    fn two_candidates_are_ambiguous() {
        let files = [("x.luau", "return 1"), ("x.lua", "return 2")];
        assert!(run(&files, "return require('./x')").is_err_and(|e| e.to_string().contains("ambiguous")));
    }

    #[test]
    fn lutes_library_is_mounted_at_std_whatever_the_project_says() {
        let files = [(".luaurc", r#"{"aliases": {"std": "./mine"}}"#), ("mine/json.luau", "return 'mine'")];
        assert_eq!(
            run(&files, "return type(require('@std/json').serialize)").ok().as_deref(),
            Some("function")
        );
    }

    #[test]
    fn a_project_alias_resolves_from_its_configuration() {
        let files =
            [(".luaurc", r#"{"aliases": {"util": "./lib/util"}}"#), ("lib/util/init.luau", "return 'util'")];
        assert_eq!(run(&files, "return require('@util')").ok().as_deref(), Some("util"));
    }
}

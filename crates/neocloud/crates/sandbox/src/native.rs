//! Native modules the node's operator installed: shared libraries built with `neoc-module`, in the places the node's own
//! `LUA_CPATH` names (the templates of `package.cpath`, which every app VM starts with).
//!
//! A library is the process's full power, so only the operator installs one, and apps never carry their own: a
//! `.so`/`.dylib`/`.dll` in an app's archive is refused at deploy. Every library the cpath templates match is checked at
//! startup (it opens, was built for this neoc's ABI, exports its entry point); one that fails is logged and left out. Each
//! becomes an offered module of kind `native` named by what `?` stands for in its file's name (`hello_native.so` and
//! `libhello_native.so` are `hello_native` under `./?.so` and `./lib?.so`), grantable like any module: an app's
//! `require` loads it only when it has been granted, and an app that assigns its own `package.cpath` finds nothing more.
//!
//! With no `LUA_CPATH` in the node's environment there are none. A cluster's nodes each have their own environment, so a
//! module must be installed on every node an app may run on; the heartbeat tells the cluster view which nodes have which.

use neoc_native::DynamicLoader;
use neoc_vm::{
    PackageConfig, mlua,
    resolve::{NativeLoader, normalize, templates},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

/// The line the console shows beside a native module that has no `<name>.json` with a `summary`.
pub const DEFAULT_SUMMARY: &str = "Native module installed on this node";

/// A library found through the node's cpath.
#[derive(Debug, Clone)]
pub struct Installed {
    pub name: String,
    pub summary: String,
    /// The library's file, as `package.cpath` expands to it (normalised: what the C loader asks about).
    path: String,
}

/// The libraries installed on this node.
#[derive(Default)]
pub struct NativeModules {
    modules: BTreeMap<String, Installed>,
    loader: Arc<DynamicLoader>,
}

/// The folder and the file-name pattern of a cpath template (`/opt/n/lib?.so` is `/opt/n` and `lib?.so`), when the
/// only `?` is in the file name: the only shape whose files can be listed.
fn listable(template: &str) -> Option<(&str, &str)> {
    let (dir, pattern) = template
        .rsplit_once('/')
        .map_or((".", template), |(dir, pattern)| (if dir.is_empty() { "/" } else { dir }, pattern));
    (pattern.matches('?').count() == 1 && !dir.contains('?')).then_some((dir, pattern))
}

/// What `?` stands for in `file` under `pattern`, if the file matches it.
fn stands_for<'a>(pattern: &str, file: &'a str) -> Option<&'a str> {
    let (before, after) = pattern.split_once('?')?;
    file.strip_prefix(before)?.strip_suffix(after).filter(|name| !name.is_empty())
}

impl NativeModules {
    /// The libraries this node's `LUA_CPATH` names: none when the variable is not set, so a node installs nothing by
    /// default and a stray library in the working directory is never offered.
    pub fn from_env() -> Self {
        let cpath = std::env::var_os("LUA_CPATH").map(|_| PackageConfig::default().cpath());
        Self::scan(cpath.as_deref())
    }

    /// The libraries the templates of `cpath` match that load here; those that don't are logged and left out. With no
    /// cpath there are none.
    pub fn scan(cpath: Option<&str>) -> Self {
        let mut found = Self::default();
        for template in cpath.into_iter().flat_map(templates) {
            let Some((dir, pattern)) = listable(template) else {
                tracing::debug!(template, "a cpath template with `?` in a folder lists no native modules");
                continue;
            };
            found.scan_dir(Path::new(dir), pattern);
        }
        found
    }

    fn scan_dir(&mut self, dir: &Path, pattern: &str) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut files: Vec<PathBuf> =
            entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|file| file.is_file()).collect();
        files.sort();
        for file in files {
            let Some(name) =
                file.file_name().and_then(|name| name.to_str()).and_then(|file| stands_for(pattern, file))
            else {
                continue;
            };
            if self.modules.contains_key(name) {
                continue;
            }
            if !neocloud_domain::apis::is_native_name(name) {
                tracing::warn!(file = %file.display(), "a native module's file is named for the module: use letters, digits, - and _; skipped");
                continue;
            }
            let path = normalize(&file.to_string_lossy());
            if let Err(reason) = neoc_native::check(&path, name) {
                tracing::warn!(%reason, "native module skipped");
                continue;
            }
            let summary = summary(dir, name);
            tracing::info!(module = name, "native module installed");
            self.modules.insert(name.to_owned(), Installed { name: name.to_owned(), summary, path });
        }
    }

    /// The installed modules, by name.
    pub fn installed(&self) -> impl Iterator<Item = &Installed> {
        self.modules.values()
    }

    pub fn names(&self) -> Vec<String> {
        self.modules.keys().cloned().collect()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.modules.contains_key(name)
    }

    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// The native modules among `modules` (bare names) that aren't installed here.
    pub fn missing<'a>(&self, modules: impl IntoIterator<Item = &'a String>) -> Vec<&'a String> {
        modules
            .into_iter()
            .filter(|m| neocloud_domain::apis::kind(m) == "native" && !self.contains(m))
            .collect()
    }

    /// The loader of an app's `package`: it finds every installed library, and loads those `granted` to `app`.
    pub fn loader_for(&self, app: &str, granted: &BTreeSet<String>) -> Arc<dyn NativeLoader> {
        Arc::new(AppLoader {
            app: app.to_owned(),
            paths: self.modules.values().map(|module| (module.path.clone(), module.name.clone())).collect(),
            granted: granted.clone(),
            loader: self.loader.clone(),
        })
    }
}

/// `summary` from `<name>.json` beside the library, else the default.
fn summary(dir: &Path, name: &str) -> String {
    std::fs::read(dir.join(format!("{name}.json")))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|json| json["summary"].as_str().map(str::to_owned))
        .filter(|summary| !summary.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SUMMARY.to_owned())
}

struct AppLoader {
    app: String,
    /// Installed libraries: file → module name.
    paths: BTreeMap<String, String>,
    granted: BTreeSet<String>,
    loader: Arc<DynamicLoader>,
}

impl AppLoader {
    /// The installed module whose library is `path`, when this app may load it.
    fn permitted(&self, path: &str) -> mlua::Result<&str> {
        let name = self.paths.get(path).ok_or_else(|| {
            mlua::Error::runtime(format!("{path} isn't a native module installed on this node"))
        })?;
        if !self.granted.contains(name) {
            return Err(mlua::Error::runtime(format!(
                "{name} isn't granted to {}: declare it in neocloud.json \"apis\" and grant it (console: Environment)",
                self.app
            )));
        }
        Ok(name)
    }
}

impl NativeLoader for AppLoader {
    fn exists(&self, path: &str) -> bool {
        self.paths.contains_key(path)
    }

    fn open(&self, lua: &mlua::Lua, path: &str, symbol: &str) -> mlua::Result<Option<mlua::Function>> {
        self.permitted(path)?;
        self.loader.open(lua, path, symbol)
    }

    fn link(&self, path: &str) -> mlua::Result<()> {
        self.permitted(path)?;
        self.loader.link(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_lists_files_only_when_its_one_question_mark_is_in_the_file_name() {
        assert_eq!(listable("/opt/n/lib?.so"), Some(("/opt/n", "lib?.so")));
        assert_eq!(listable("./?.dylib"), Some((".", "?.dylib")));
        assert_eq!(listable("?.so"), Some((".", "?.so")));
        assert_eq!(listable("/?.so"), Some(("/", "?.so")));
        assert_eq!(listable("/opt/?/init.so"), None);
        assert_eq!(listable("/opt/n/fixed.so"), None);
    }

    #[test]
    fn the_module_name_is_what_the_question_mark_stands_for() {
        assert_eq!(stands_for("lib?.so", "libfast_hash.so"), Some("fast_hash"));
        assert_eq!(stands_for("?.so", "fast_hash.so"), Some("fast_hash"));
        assert_eq!(stands_for("lib?.so", "fast_hash.so"), None);
        assert_eq!(stands_for("?.so", ".so"), None);
    }

    #[test]
    fn nothing_is_installed_without_a_cpath_or_where_it_matches_no_library() {
        assert!(NativeModules::scan(None).is_empty());
        let dir = std::env::temp_dir().join("neocloud-native-empty");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("readme.so"), "not a library").unwrap();
        let found = NativeModules::scan(Some(&format!("{}/?.so", dir.display())));
        assert!(found.is_empty(), "a file that is not a neoc module is left out");
    }
}

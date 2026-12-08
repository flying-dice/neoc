//! `neoc.json`: the modules a project's scripts are allowed to load.
//!
//! ```json
//! { "allow": ["@neoc/http", "@neoc/fs"] }
//! ```
//!
//! `allow` names built-in modules with their namespace (`@neoc/http`) and native modules bare (`my_lib`). Where `require`
//! looks for files and libraries is not here: Luau files by name are `package.path`, which starts from `LUA_PATH` as in
//! Lua, and native libraries are reached through `.luaurc` aliases and paths.
//!
//! The file is found by walking up from the working directory, as `deno.json` is. Other keys are kept as they were
//! written, in order, when "allow always" adds a module to `allow`, which is kept sorted.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;

/// The config file's name.
pub const FILE_NAME: &str = "neoc.json";

/// Why a config file could not be read or written.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigError {
    pub path: PathBuf,
    pub detail: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.detail)
    }
}

impl std::error::Error for ConfigError {}

/// A parsed `neoc.json`: its path and the modules it allows, with every other top-level key kept raw.
#[derive(Debug)]
pub struct Config {
    pub path: PathBuf,
    pub allow: Vec<String>,
    other: Vec<(String, Box<RawValue>)>,
    /// Where `allow` sits among the keys, so a rewrite keeps the file's order.
    allow_at: Option<usize>,
}

/// The top-level object as `(key, raw value)` in file order.
struct Entries(Vec<(String, Box<RawValue>)>);

impl<'de> de::Deserialize<'de> for Entries {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Ordered;
        impl<'de> Visitor<'de> for Ordered {
            type Value = Entries;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Entries, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, Box<RawValue>>()? {
                    entries.push(entry);
                }
                Ok(Entries(entries))
            }
        }
        deserializer.deserialize_map(Ordered)
    }
}

/// The nearest `neoc.json` in `start` or a directory above it.
#[must_use]
pub fn find(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|dir| dir.join(FILE_NAME))
        .find(|candidate| candidate.is_file())
}

impl Config {
    /// Reads and checks the file at `path`.
    ///
    /// # Errors
    /// The file cannot be read, is not a JSON object, or has an `allow` that is not an array of strings.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let fail = |detail: String| ConfigError {
            path: path.to_path_buf(),
            detail,
        };
        let text = fs::read_to_string(path).map_err(|e| fail(format!("cannot read it: {e}")))?;
        Self::parse(path, &text)
    }

    /// Reads the config in `text`, which is the file at `path` (a package holds its `neoc.json` in memory).
    ///
    /// # Errors
    /// The text is not a JSON object, or has an `allow` that is not an array of strings.
    pub fn parse(path: &Path, text: &str) -> Result<Self, ConfigError> {
        let fail = |detail: String| ConfigError {
            path: path.to_path_buf(),
            detail,
        };
        let Entries(entries) =
            serde_json::from_str(text).map_err(|e| fail(format!("not valid JSON: {e}")))?;
        let mut config = Self {
            path: path.to_path_buf(),
            allow: Vec::new(),
            other: Vec::new(),
            allow_at: None,
        };
        for (key, value) in entries {
            if key == "allow" {
                config.allow = serde_json::from_str(value.get()).map_err(|_| {
                    fail("\"allow\" must be an array of module names, like [\"@neoc/http\"]".into())
                })?;
                config.allow_at = Some(config.other.len());
            } else {
                config.other.push((key, value));
            }
        }
        Ok(config)
    }

    /// The nearest config above `start`, if there is one.
    ///
    /// # Errors
    /// The file found is unreadable or malformed.
    pub fn discover(start: &Path) -> Result<Option<Self>, ConfigError> {
        find(start).map(|path| Self::load(&path)).transpose()
    }

    /// Adds `module` to `allow` (sorted, once) and writes the file back.
    ///
    /// # Errors
    /// The file cannot be written.
    pub fn add_and_save(&mut self, module: &str) -> Result<(), ConfigError> {
        if !self.allow.iter().any(|m| m == module) {
            self.allow.push(module.to_owned());
        }
        self.allow.sort();
        self.allow.dedup();
        fs::write(&self.path, self.render()).map_err(|e| ConfigError {
            path: self.path.clone(),
            detail: format!("cannot write it: {e}"),
        })
    }

    /// The file's text: the other keys exactly as they were, `allow` one module per line.
    fn render(&self) -> String {
        let allow = if self.allow.is_empty() {
            "[]".to_owned()
        } else {
            let items: Vec<String> = self
                .allow
                .iter()
                .map(|m| format!("    {}", json_string(m)))
                .collect();
            format!("[\n{}\n  ]", items.join(",\n"))
        };
        let mut members: Vec<String> = self
            .other
            .iter()
            .map(|(key, value)| format!("  {}: {}", json_string(key), value.get()))
            .collect();
        members.insert(
            self.allow_at.unwrap_or(members.len()).min(members.len()),
            format!("  \"allow\": {allow}"),
        );
        format!("{{\n{}\n}}\n", members.join(",\n"))
    }
}

/// Adds `modules` to the config file at `path`, which is made (with its folder) when it is not there yet.
///
/// # Errors
/// The file is malformed or cannot be written.
pub fn record(path: &Path, modules: &[String]) -> Result<(), ConfigError> {
    let Some((first, rest)) = modules.split_first() else {
        return Ok(());
    };
    if path.is_file() {
        let mut config = Config::load(path)?;
        modules
            .iter()
            .try_for_each(|module| config.add_and_save(module))
    } else {
        create_with(path, first)?;
        let mut config = Config::load(path)?;
        rest.iter()
            .try_for_each(|module| config.add_and_save(module))
    }
}

/// A config file at `path` (its folder made if need be), created holding just `module`: where "allow always" writes
/// when there is no config yet.
///
/// # Errors
/// The file cannot be written.
pub fn create_with(path: &Path, module: &str) -> Result<(), ConfigError> {
    let mut config = Config {
        path: path.to_path_buf(),
        allow: Vec::new(),
        other: Vec::new(),
        allow_at: None,
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| ConfigError {
            path: folder.to_path_buf(),
            detail: format!("cannot create it: {e}"),
        })?;
    }
    config.add_and_save(module)
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn the_nearest_config_above_is_found() {
        let root = dir();
        let nested = root.path().join("a/b");
        fs::create_dir_all(&nested).unwrap();
        assert_eq!(find(&nested), None);
        fs::write(root.path().join(FILE_NAME), "{}").unwrap();
        assert_eq!(find(&nested), Some(root.path().join(FILE_NAME)));
        fs::write(root.path().join("a").join(FILE_NAME), "{}").unwrap();
        assert_eq!(find(&nested), Some(root.path().join("a").join(FILE_NAME)));
    }

    #[test]
    fn allow_is_read_and_a_missing_one_is_empty() {
        let root = dir();
        let path = root.path().join(FILE_NAME);
        fs::write(&path, r#"{ "allow": ["@neoc/http", "@neoc/fs"] }"#).unwrap();
        assert_eq!(
            Config::load(&path).unwrap().allow,
            ["@neoc/http", "@neoc/fs"]
        );
        fs::write(&path, "{}").unwrap();
        assert!(Config::load(&path).unwrap().allow.is_empty());
    }

    #[test]
    fn a_malformed_file_names_itself() {
        let root = dir();
        let path = root.path().join(FILE_NAME);
        fs::write(&path, "{ nope").unwrap();
        let err = Config::load(&path).unwrap_err();
        assert!(
            err.to_string().contains("neoc.json") && err.detail.contains("not valid JSON"),
            "{err}"
        );
        fs::write(&path, r#"{"allow": "@neoc/http"}"#).unwrap();
        assert!(
            Config::load(&path)
                .unwrap_err()
                .detail
                .contains("array of module names")
        );
        fs::write(&path, "[1]").unwrap();
        assert!(Config::load(&path).is_err());
    }

    #[test]
    fn adding_keeps_other_keys_in_place_and_sorts_allow() {
        let root = dir();
        let path = root.path().join(FILE_NAME);
        fs::write(
            &path,
            "{\n  \"name\": \"x\",\n  \"allow\": [\"@neoc/fs\"],\n  \"extra\": {\"a\":  [1,2]}\n}",
        )
        .unwrap();
        let mut config = Config::load(&path).unwrap();
        config.add_and_save("@neoc/http").unwrap();
        config.add_and_save("@neoc/http").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "{\n  \"name\": \"x\",\n  \"allow\": [\n    \"@neoc/fs\",\n    \"@neoc/http\"\n  ],\n  \"extra\": {\"a\":  [1,2]}\n}\n"
        );
        assert_eq!(
            Config::load(&path).unwrap().allow,
            ["@neoc/fs", "@neoc/http"]
        );
    }

    #[test]
    fn a_file_without_allow_gets_one_at_the_end() {
        let root = dir();
        let path = root.path().join(FILE_NAME);
        fs::write(&path, r#"{"name":"x"}"#).unwrap();
        Config::load(&path)
            .unwrap()
            .add_and_save("@neoc/json")
            .unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "{\n  \"name\": \"x\",\n  \"allow\": [\n    \"@neoc/json\"\n  ]\n}\n"
        );
    }

    #[test]
    fn several_modules_are_recorded_into_a_new_or_an_existing_file() {
        let root = dir();
        let path = root.path().join("trust").join(FILE_NAME);
        let modules = ["@neoc/fs".to_owned(), "@neoc/json".to_owned()];
        record(&path, &modules).unwrap();
        record(&path, &["@neoc/http".to_owned()]).unwrap();
        assert_eq!(
            Config::load(&path).unwrap().allow,
            ["@neoc/fs", "@neoc/http", "@neoc/json"]
        );
    }

    #[test]
    fn a_new_file_is_created_with_its_folder() {
        let root = dir();
        let path = root.path().join("a/b").join(FILE_NAME);
        create_with(&path, "@neoc/json").unwrap();
        assert_eq!(Config::load(&path).unwrap().allow, ["@neoc/json"]);
    }
}

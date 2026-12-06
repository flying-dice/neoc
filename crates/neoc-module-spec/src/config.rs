//! The module's `bench/kit.toml`, as the kit reads it: the module's name, the bench gate and the references.

use std::path::{Path, PathBuf};

/// What the spec reads from the module's kit.toml.
#[derive(Debug, Clone)]
pub struct Config {
    /// The kit.toml read.
    pub path: PathBuf,
    /// The require and grant name (`[module] name`).
    pub module: String,
    /// The module's cargo project (`[module] path`, relative to kit.toml), where `types/<name>.d.luau` lies.
    pub project: PathBuf,
    /// The bench gate: a gated operation fails over this many times a reference's time (`[bench] max_ratio`, the
    /// kit's default 1.0).
    pub max_ratio: f64,
    /// Over this a gated operation passes with a warning (`[bench] warn_ratio`), if set.
    pub warn_ratio: Option<f64>,
    /// The references the module is benched against (`[[reference]]`).
    pub references: Vec<Reference>,
}

/// One `[[reference]]`.
#[derive(Debug, Clone)]
pub struct Reference {
    /// Its name, as the bench report keys it: `name`, or the kit's default (the git repository's last part, or the
    /// kind).
    pub name: String,
    /// The operations it gates, if not all (`gate`).
    pub gate: Option<Vec<String>>,
}

impl Config {
    /// Reads `SPEC_CONFIG`, or `<manifest_dir>/bench/kit.toml`.
    pub fn load(manifest_dir: &Path) -> Config {
        let path = std::env::var_os("SPEC_CONFIG")
            .map_or_else(|| manifest_dir.join("bench/kit.toml"), PathBuf::from);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!("{}: {e}: the spec reads the module's name from its kit.toml", path.display())
        });
        Config::parse(path, &text)
    }

    /// The configuration in `text`, read from `path`.
    pub fn parse(path: PathBuf, text: &str) -> Config {
        let data: toml::Table = text.parse().unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let module = data
            .get("module")
            .and_then(|m| m.get("name"))
            .and_then(toml::Value::as_str)
            .unwrap_or_else(|| panic!("{}: [module] has no name", path.display()))
            .to_owned();
        let relative =
            data.get("module").and_then(|m| m.get("path")).and_then(toml::Value::as_str).unwrap_or(".");
        let project = path.parent().unwrap_or(Path::new(".")).join(relative);
        let bench = data.get("bench");
        // a bench limit written as a whole number: far below 2^53, where f64 is exact
        #[allow(clippy::cast_precision_loss)]
        let number = |key: &str| {
            bench.and_then(|b| b.get(key)).and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)))
        };
        let references = match data.get("reference") {
            Some(toml::Value::Array(list)) => {
                list.iter().filter_map(toml::Value::as_table).map(Reference::read).collect()
            }
            Some(toml::Value::Table(one)) => vec![Reference::read(one)],
            _ => Vec::new(),
        };
        Config {
            path,
            module,
            project,
            max_ratio: number("max_ratio").unwrap_or(1.0),
            warn_ratio: number("warn_ratio"),
            references,
        }
    }
}

impl Reference {
    fn read(table: &toml::Table) -> Reference {
        let text = |key: &str| table.get(key).and_then(toml::Value::as_str);
        let kind = text("kind").unwrap_or("openresty");
        let name = text("name").map_or_else(
            || {
                text("git")
                    .unwrap_or(kind)
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap_or(kind)
                    .to_owned()
            },
            str::to_owned,
        );
        let gate = table
            .get("gate")
            .and_then(toml::Value::as_array)
            .map(|ops| ops.iter().filter_map(toml::Value::as_str).map(str::to_owned).collect());
        Reference { name, gate }
    }

    /// Whether it gates `operation`.
    pub fn gates(&self, operation: &str) -> bool {
        self.gate.as_ref().is_none_or(|ops| ops.iter().any(|op| op == operation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_module_gate_and_references_as_the_kit_does() {
        let config = Config::parse(
            "/work/bench/kit.toml".into(),
            r#"
            [module]
            name = "simd_json"
            path = ".."
            [bench]
            max_ratio = 2
            [[reference]]
            name = "openresty-cjson"
            [[reference]]
            kind = "lua"
            git = "https://github.com/x/lua-toml/"
            gate = ["decode"]
            [[reference]]
            kind = "openresty"
            "#,
        );
        assert_eq!(config.module, "simd_json");
        assert_eq!(config.project, Path::new("/work/bench/.."));
        assert_eq!((config.max_ratio, config.warn_ratio), (2.0, None));
        let names: Vec<&str> = config.references.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["openresty-cjson", "lua-toml", "openresty"]);
        assert!(config.references[0].gates("encode") && config.references[1].gates("decode"));
        assert!(!config.references[1].gates("encode"));
    }

    #[test]
    fn defaults_follow_the_kit() {
        let config = Config::parse("kit.toml".into(), "[module]\nname = \"m\"\n[reference]\nname = \"r\"\n");
        assert_eq!((config.max_ratio, config.project.as_path()), (1.0, Path::new(".")));
        assert_eq!(config.references.len(), 1);
        assert!(Config::parse("kit.toml".into(), "[module]\nname = \"m\"\n").references.is_empty());
    }
}

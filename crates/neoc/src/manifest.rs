//! The project manifest `neoc build` reads: `loom.config.luau` while neoc pins Lute v1.0.0 (design 009).
//!
//! The file is Luau that returns a table. Loom reads `package` and ignores the rest; neoc reads `neoc`. A build must not
//! run a project's code, so the file is evaluated in a Luau state with no libraries at all (no `require`, `io`, `os`,
//! `debug`, `print`, `loadstring`), a memory limit and a step limit, and what it returns must be plain data: tables,
//! strings, numbers and booleans, nested and sized within limits. A function, a userdata or a thread in the result is an
//! error. `loom.lock.luau`, which the installer writes, is read the same way.

use std::time::{Duration, Instant};

use mlua::{Lua, LuaOptions, StdLib, Value, VmState};
use neoc_package::ntar::Target;
use serde_json::{Map, Number, Value as Json};

/// The largest manifest or lock file read.
pub(crate) const MAX_SOURCE: usize = 256 * 1024;
/// How much memory evaluating one may use.
const MAX_MEMORY: usize = 16 * 1024 * 1024;
/// How long evaluating one may take.
const MAX_TIME: Duration = Duration::from_secs(2);
/// How deeply the result may nest, and how many values it may hold.
const MAX_DEPTH: usize = 16;
const MAX_NODES: usize = 20_000;

/// The globals a manifest may use: pure computation over its own data, no input or output.
const PURE: &[&str] = &[
    "assert", "error", "ipairs", "math", "next", "pairs", "pcall", "select", "string", "table",
    "tonumber", "tostring", "type",
];

/// What the project says about the app (`package` and `neoc` of the manifest).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// `package.name`.
    pub name: String,
    /// `package.version`.
    pub version: String,
    /// The packages `package.dependencies` names: `(name, rev)` of each direct dependency.
    pub dependencies: Vec<(String, String)>,
    /// `neoc.runtime`: the neoc release the app targets.
    pub runtime: String,
    /// `neoc.entry`: the script to run.
    pub entry: String,
    /// `neoc.allow`: the grants the app requests.
    pub allow: Vec<String>,
    /// `neoc.targets`: the platforms to build for (this machine's when it names none).
    pub targets: Vec<Target>,
    /// `neoc.exclude`: paths (files, or folders with everything below) the app does not carry.
    pub exclude: Vec<String>,
}

/// Evaluates `text` as a data-only Luau chunk called `what`.
///
/// # Errors
/// The text is too large, fails, runs too long, uses too much memory or returns more than plain data.
pub fn evaluate(text: &str, what: &str) -> Result<Json, String> {
    if text.len() > MAX_SOURCE {
        return Err(format!("{what} is over {} KiB", MAX_SOURCE / 1024));
    }
    let lua =
        Lua::new_with(StdLib::NONE, LuaOptions::default()).map_err(|e| format!("{what}: {e}"))?;
    lua.sandbox(true).map_err(|e| format!("{what}: {e}"))?;
    lua.set_memory_limit(MAX_MEMORY)
        .map_err(|e| format!("{what}: {e}"))?;
    let started = Instant::now();
    lua.set_interrupt(move |_| {
        if started.elapsed() > MAX_TIME {
            Err(mlua::Error::runtime("it ran for over 2 seconds"))
        } else {
            Ok(VmState::Continue)
        }
    });
    // the chunk's globals are a handful of pure functions and tables: nothing that reads, writes, loads or prints
    let globals = lua.create_table().map_err(|e| format!("{what}: {e}"))?;
    for name in PURE {
        if let Ok(value) = lua.globals().get::<Value>(*name) {
            globals
                .set(*name, value)
                .map_err(|e| format!("{what}: {e}"))?;
        }
    }
    let value = lua
        .load(text)
        .set_mode(mlua::chunk::ChunkMode::Text)
        .set_name(format!("={what}"))
        .set_environment(globals)
        .eval::<Value>()
        .map_err(|e| format!("{what}: {}", first_line(&e.to_string())))?;
    let mut nodes = 0;
    to_json(&value, 0, &mut nodes).map_err(|e| format!("{what}: {e}"))
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or(text)
}

fn to_json(value: &Value, depth: usize, nodes: &mut usize) -> Result<Json, String> {
    *nodes += 1;
    if *nodes > MAX_NODES || depth > MAX_DEPTH {
        return Err("it returns more data than a manifest holds".to_owned());
    }
    Ok(match value {
        Value::Nil => Json::Null,
        Value::Boolean(b) => Json::Bool(*b),
        Value::Integer(i) => Json::Number((*i).into()),
        Value::Number(n) => Number::from_f64(*n).map_or(Json::Null, Json::Number),
        Value::String(s) => Json::String(
            s.to_str()
                .map_err(|_| "a string that is not UTF-8".to_owned())?
                .to_owned(),
        ),
        Value::Table(table) => {
            let length = table.raw_len();
            let mut entries = Vec::new();
            for pair in table.clone().pairs::<Value, Value>() {
                let (key, item) = pair.map_err(|e| e.to_string())?;
                entries.push((key, item));
            }
            if length > 0 && entries.len() == length {
                let mut items = vec![Json::Null; length];
                for (key, item) in &entries {
                    let at = match key {
                        Value::Integer(i) => {
                            usize::try_from(*i).ok().and_then(|i| i.checked_sub(1))
                        }
                        _ => None,
                    };
                    let slot = at
                        .and_then(|at| items.get_mut(at))
                        .ok_or("a list with a gap")?;
                    *slot = to_json(item, depth + 1, nodes)?;
                }
                Json::Array(items)
            } else {
                let mut map = Map::new();
                for (key, item) in &entries {
                    let Value::String(key) = key else {
                        return Err("a table mixes a list with named fields, or has a key that is not a string".to_owned());
                    };
                    let key = key
                        .to_str()
                        .map_err(|_| "a key that is not UTF-8".to_owned())?
                        .to_owned();
                    map.insert(key, to_json(item, depth + 1, nodes)?);
                }
                Json::Object(map)
            }
        }
        other => {
            return Err(format!(
                "it returns {}, and a manifest holds only plain data",
                other.type_name()
            ));
        }
    })
}

fn text_of<'a>(
    table: &'a Map<String, Json>,
    field: &str,
    whole: &str,
) -> Result<Option<&'a str>, String> {
    match table.get(field) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(s)) => Ok(Some(s)),
        Some(_) => Err(format!("{whole}.{field} must be a string")),
    }
}

fn list_of(table: &Map<String, Json>, field: &str, whole: &str) -> Result<Vec<String>, String> {
    match table.get(field) {
        None | Some(Json::Null) => Ok(Vec::new()),
        // an empty table is an empty object once read
        Some(Json::Object(map)) if map.is_empty() => Ok(Vec::new()),
        Some(Json::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("{whole}.{field} must be a list of strings"))
            })
            .collect(),
        Some(_) => Err(format!("{whole}.{field} must be a list of strings")),
    }
}

fn object<'a>(value: &'a Json, what: &str) -> Result<&'a Map<String, Json>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{what} must be a table"))
}

/// The fields of `neoc` this build reads: any other is a mistake worth naming.
const NEOC_FIELDS: &[&str] = &["runtime", "entry", "allow", "targets", "exclude"];

/// Reads the project manifest.
///
/// # Errors
/// The manifest is not data, lacks `package.name`, `package.version`, `neoc.runtime` or `neoc.entry`, or holds a field
/// of the wrong kind or an unknown target.
pub fn read(text: &str) -> Result<Manifest, String> {
    const FILE: &str = "loom.config.luau";
    let value = evaluate(text, FILE)?;
    let root = object(&value, FILE)?;
    let package = root
        .get("package")
        .ok_or_else(|| format!("{FILE} has no package table"))?;
    let package = object(package, "package")?;
    let name = text_of(package, "name", "package")?
        .ok_or("package.name is missing")?
        .to_owned();
    let version = text_of(package, "version", "package")?
        .ok_or("package.version is missing")?
        .to_owned();
    let mut dependencies = Vec::new();
    if let Some(Json::Object(map)) = package.get("dependencies") {
        for (dependency, spec) in map {
            let rev = spec
                .as_object()
                .and_then(|spec| spec.get("rev"))
                .and_then(Json::as_str);
            // the key is the name the project uses; the installer writes `Packages/<name>@<rev>` for the package's own
            // `name` when the spec has one (Loom's optional field), else for the key
            let installed = match spec.as_object().and_then(|spec| spec.get("name")) {
                None | Some(Json::Null) => dependency.clone(),
                Some(Json::String(name)) => name.clone(),
                Some(_) => {
                    return Err(format!(
                        "package.dependencies.{dependency}.name must be a string"
                    ));
                }
            };
            dependencies.push((
                installed,
                rev.ok_or_else(|| format!("package.dependencies.{dependency} has no rev"))?
                    .to_owned(),
            ));
        }
    }
    let neoc = root.get("neoc").ok_or_else(|| {
        format!("{FILE} has no neoc table: it names the release, entry and targets the app is built for (design 009)")
    })?;
    let neoc = object(neoc, "neoc")?;
    if let Some(unknown) = neoc.keys().find(|key| !NEOC_FIELDS.contains(&key.as_str())) {
        return Err(format!(
            "neoc.{unknown} is not a field neoc reads (it reads {})",
            NEOC_FIELDS.join(", ")
        ));
    }
    let runtime = text_of(neoc, "runtime", "neoc")?
        .ok_or("neoc.runtime is missing: name the neoc release the app targets")?
        .to_owned();
    let entry = text_of(neoc, "entry", "neoc")?
        .ok_or("neoc.entry is missing: name the script to run")?
        .to_owned();
    let targets = list_of(neoc, "targets", "neoc")?
        .into_iter()
        .map(|name| {
            Target::parse(&name).ok_or_else(|| {
                let all: Vec<&str> = Target::ALL.iter().map(|target| target.as_str()).collect();
                format!(
                    "neoc.targets: '{name}' is not a target ({})",
                    all.join(", ")
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Manifest {
        name,
        version,
        dependencies,
        runtime,
        entry,
        allow: list_of(neoc, "allow", "neoc")?,
        targets,
        exclude: list_of(neoc, "exclude", "neoc")?,
    })
}

/// The folders `loom.lock.luau` says the installer wrote, direct and transitive: each `installPath`.
///
/// # Errors
/// The lock is not data of the installer's shape.
pub fn lock_install_paths(text: &str) -> Result<Vec<String>, String> {
    const FILE: &str = "loom.lock.luau";
    let value = evaluate(text, FILE)?;
    let root = object(&value, FILE)?;
    let Some(dependencies) = root.get("dependencies") else {
        return Ok(Vec::new());
    };
    let mut paths = Vec::new();
    for (key, entry) in object(dependencies, "dependencies")? {
        let path = entry
            .as_object()
            .and_then(|entry| entry.get("installPath"))
            .and_then(Json::as_str)
            .ok_or_else(|| format!("{FILE}: {key} has no installPath"))?;
        paths.push(path.to_owned());
    }
    paths.sort();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
        local runtime = "0.3.0"
        return {
            package = { name = "hasher", version = "1.0.0", dependencies = { hashkit = { rev = "v1.0.0", source = "x", sourceKind = "github" } } },
            neoc = { runtime = runtime, entry = "main.luau", allow = { "fast_hash" }, targets = { "linux_x64", "windows_x64" } },
        }"#;

    #[test]
    fn a_manifest_is_read_as_data() {
        let manifest = read(GOOD).unwrap();
        assert_eq!(manifest.name, "hasher");
        assert_eq!(
            manifest.dependencies,
            [("hashkit".to_owned(), "v1.0.0".to_owned())]
        );
        assert_eq!(manifest.runtime, "0.3.0");
        assert_eq!(manifest.allow, ["fast_hash"]);
        assert_eq!(manifest.targets, [Target::LinuxX64, Target::WindowsX64]);
    }

    #[test]
    fn a_manifest_has_no_capabilities_and_is_bounded() {
        for (text, says) in [
            ("return require('@lute/fs')", "nil value"),
            ("print('x') return {}", "nil value"),
            ("return io.open('x')", "index nil"),
            ("return os.getenv('HOME')", "index nil"),
            ("return loadstring('return 1')()", "nil value"),
            ("while true do end", "2 seconds"),
            ("return { f = function() end }", "plain data"),
            ("error('boom')", "boom"),
            (
                "local t = {} for i = 1, 1e9 do t[i] = ('x'):rep(1000) end return t",
                "",
            ),
        ] {
            let error = evaluate(text, "m").unwrap_err();
            assert!(error.contains(says), "{text}: {error}");
        }
        let deep = format!("return {}1{}", "{".repeat(40), "}".repeat(40));
        assert!(evaluate(&deep, "m").unwrap_err().contains("more data"));
        assert!(
            evaluate(&" ".repeat(MAX_SOURCE + 1), "m")
                .unwrap_err()
                .contains("KiB")
        );
    }

    #[test]
    fn a_dependency_is_installed_under_its_own_name_when_it_has_one() {
        let text = "return { package = { name = 'a', version = '1', dependencies = {            alias = { name = 'Real', rev = 'v2', source = 'x', sourceKind = 'github' },            plain = { rev = 'v3', source = 'x', sourceKind = 'github' } } },            neoc = { runtime = '1', entry = 'm' } }";
        let mut deps = read(text).unwrap().dependencies;
        deps.sort();
        assert_eq!(
            deps,
            [
                ("Real".to_owned(), "v2".to_owned()),
                ("plain".to_owned(), "v3".to_owned())
            ]
        );
        let bad = text.replace("name = 'Real'", "name = 7");
        assert!(read(&bad).unwrap_err().contains("name must be a string"));
    }

    #[test]
    fn what_is_missing_or_mistaken_is_named() {
        let without = |field: &str| GOOD.replace(field, "other =");
        for (text, says) in [
            ("return { neoc = {} }", "package"),
            (
                "return { package = { name = 'a', version = '1' } }",
                "no neoc table",
            ),
            (
                "return { package = { name = 'a', version = '1' }, neoc = { entry = 'm' } }",
                "neoc.runtime",
            ),
            (
                "return { package = { name = 'a', version = '1' }, neoc = { runtime = '1' } }",
                "neoc.entry",
            ),
            (
                "return { package = { name = 'a', version = '1' }, neoc = { runtime = '1', entry = 'm', target = {} } }",
                "neoc.target ",
            ),
            (
                "return { package = { name = 'a', version = '1' }, neoc = { runtime = '1', entry = 'm', targets = { 'beos' } } }",
                "'beos'",
            ),
            (
                "return { package = { name = 'a', version = 1 }, neoc = {} }",
                "package.version must be a string",
            ),
        ] {
            assert!(read(text).unwrap_err().contains(says), "{text}");
        }
        assert!(read(&without("name")).is_err());
    }

    #[test]
    fn the_lock_names_every_install_path_direct_and_transitive() {
        let lock = r#"return { version = 2, dependencies = {
            ["B@v1"] = { installPath = "Packages/B@v1", name = "B", dependencies = {} },
            ["A@v1"] = { installPath = "Packages/A@v1", name = "A", dependencies = { B = "B@v1" } } },
            packages = {"A@v1"} }"#;
        assert_eq!(
            lock_install_paths(lock).unwrap(),
            ["Packages/A@v1", "Packages/B@v1"]
        );
        assert!(lock_install_paths("return { dependencies = { x = {} } }").is_err());
    }
}

//! Executable acceptance checks for the public embedding API used by `spec/neoc` stories 019 and 025.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};

use neoc_vm::mlua::{self, Function, Lua};
use neoc_vm::modules::{CallSite, RequirePolicy};
use neoc_vm::resolve::{DEFAULT_PATH, FsSource, MemorySource, NativeLoader};
use neoc_vm::{Life, PackageConfig, package};

fn engine(config: &PackageConfig) -> Lua {
    package::make_engine(Life::new(), config).expect("build the embedded runtime")
}

fn module_source() -> Arc<MemorySource> {
    Arc::new(MemorySource::new([("virtual/nested/module.luau".into(), b"return 'from memory'".to_vec())]))
}

fn config() -> PackageConfig {
    PackageConfig {
        lua_path: Some("./virtual/?.luau".into()),
        lua_cpath: Some("native/?.so".into()),
        ..PackageConfig::default()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Decision {
    module: String,
    library: Option<String>,
    site: CallSite,
}

#[derive(Default)]
struct Policy(Mutex<Vec<Decision>>);

impl RequirePolicy for Policy {
    fn permit(&self, module: &str, site: &CallSite) -> Result<(), String> {
        self.0.lock().expect("record built-in policy call").push(Decision {
            module: module.into(),
            library: None,
            site: site.clone(),
        });
        if module == "@neoc/base64" {
            return Err("embedder declines base64".into());
        }
        Ok(())
    }

    fn permit_native(&self, module: &str, file: &str, site: &CallSite) -> Result<(), String> {
        self.0.lock().expect("record native policy call").push(Decision {
            module: module.into(),
            library: Some(file.into()),
            site: site.clone(),
        });
        if module == "denied" {
            return Err("embedder declines native library".into());
        }
        Ok(())
    }
}

#[derive(Default)]
struct Loader(Mutex<Vec<String>>);

impl NativeLoader for Loader {
    fn exists(&self, path: &str) -> bool {
        matches!(path, "native/allowed.so" | "native/denied.so")
    }

    fn open(&self, lua: &Lua, path: &str, symbol: &str) -> mlua::Result<Option<Function>> {
        self.0.lock().expect("record native open").push(format!("{path}:{symbol}"));
        if matches!((path, symbol), ("native/allowed.so", "luaopen_allowed")) {
            return lua.create_function(|_, module: String| Ok(format!("native {module}"))).map(Some);
        }
        Ok(None)
    }

    fn link(&self, path: &str) -> mlua::Result<()> {
        Err(mlua::Error::external(format!("linking {path} is not part of this fixture")))
    }
}

#[test]
fn embedder_chooses_builtin_modules() {
    let lua = engine(&config().allowing(&["@neoc/time"]));
    lua.load(
        r#"
        -- the built-ins are the `@neoc` mount, not entries of `package.preload`
        assert(next(package.preload) == nil)
        assert(type(require("@neoc/time")) == "table")
        local ok, err = pcall(require, "@neoc/base64")
        assert(not ok and string.find(tostring(err), 'unknown module "@neoc/base64"', 1, true), tostring(err))
    "#,
    )
    .exec()
    .expect("only the requested built-in is offered");
}

#[test]
fn embedder_supplies_policy() {
    let policy = Arc::new(Policy::default());
    let loader = Arc::new(Loader::default());
    let lua = engine(
        &config()
            .allowing(&["@neoc/time", "@neoc/base64"])
            .policed(policy.clone())
            .loading_native(loader.clone()),
    );
    assert!(policy.0.lock().unwrap().is_empty(), "constructing the engine must not consult policy");
    lua.load(concat!(
        "assert(type(require('@neoc/time')) == 'table')\n",
        "local b, b_err = pcall(require, '@neoc/base64')\n",
        "assert(require('allowed') == 'native allowed')\n",
        "local n, n_err = pcall(require, 'denied')\n",
        "assert(not b and string.find(tostring(b_err), 'embedder declines base64', 1, true))\n",
        "assert(not n and string.find(tostring(n_err), 'embedder declines native library', 1, true))\n",
    ))
    .set_name("@policy.luau")
    .exec()
    .expect("embedded policy permits and refuses both kinds of module");
    let decisions = policy.0.lock().unwrap();
    let actual: Vec<_> = decisions
        .iter()
        .map(|d| (d.module.as_str(), d.library.as_deref(), d.site.chunk.as_str(), d.site.line))
        .collect();
    assert_eq!(
        actual,
        [
            ("@neoc/time", None, "policy.luau", 1),
            ("@neoc/base64", None, "policy.luau", 2),
            ("allowed", Some("native/allowed.so"), "policy.luau", 3),
            ("denied", Some("native/denied.so"), "policy.luau", 4),
        ]
    );
    assert_eq!(*loader.0.lock().unwrap(), ["native/allowed.so:luaopen_allowed"]);
}

#[test]
fn embedder_supplies_module_source() {
    let memory = engine(&config().reading(module_source()));
    let value: String =
        memory.load("return require('nested.module')").eval().expect("load from the embedder's root");
    assert_eq!(value, "from memory");
}

#[test]
fn no_source_reads_no_files() {
    let directory = tempfile::tempdir().expect("fixture directory");
    std::fs::write(directory.path().join("disk_only.luau"), "return 'from disk'")
        .expect("write a real module");
    let config =
        PackageConfig { lua_path: Some(format!("{}/?.luau", directory.path().display())), ..config() };
    assert!(engine(&config).load("return require('disk_only')").eval::<String>().is_err());
    let value: String = engine(&config.reading(Arc::new(FsSource)))
        .load("return require('disk_only')")
        .eval()
        .expect("filesystem control");
    assert_eq!(value, "from disk");
}

#[test]
fn native_code_needs_a_loader() {
    let directory = tempfile::tempdir().expect("fixture directory");
    let library = directory.path().join("allowed.so");
    std::fs::write(&library, b"fixture at a candidate native path").expect("create candidate library");
    let no_loader =
        PackageConfig { lua_cpath: Some(format!("{}/?.so", directory.path().display())), ..config() };
    let script = "return require('allowed')";
    let error =
        engine(&no_loader).load(script).eval::<String>().expect_err("native lookup needs an explicit loader");
    // the candidate as the `cpath` template spells it (`/` before the name, whatever the platform's separator)
    assert!(
        error.to_string().contains(&format!("no file '{}/allowed.so'", directory.path().display())),
        "{error}"
    );
    let value: String = engine(&config().loading_native(Arc::new(Loader::default())))
        .load(script)
        .eval()
        .expect("explicit native loader");
    assert_eq!(value, "native allowed");
}

#[test]
fn embedder_supplies_search_paths() {
    let config = PackageConfig { lua_path: Some("./virtual/?.luau;;".into()), ..config() };
    let (path, cpath): (String, String) =
        engine(&config).load("return package.path, package.cpath").eval().expect("inspect the chosen paths");
    assert_eq!(path, format!("./virtual/?.luau;{DEFAULT_PATH};"));
    assert_eq!(cpath, "native/?.so");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn worker_inherits_embedding_choices() {
    let policy = Arc::new(Policy::default());
    let loader = Arc::new(Loader::default());
    let lua = engine(
        &config()
            .allowing(&["@neoc/thread", "@neoc/base64"])
            .reading(module_source())
            .policed(policy.clone())
            .loading_native(loader.clone()),
    );
    let reply: String = lua
        .load(
            r#"
        local thread = require("@neoc/thread")
        local worker = assert(thread.spawn([[
            local offered, missing = pcall(require, "@neoc/time")
            assert(not offered and string.find(tostring(missing), 'unknown module "@neoc/time"', 1, true))
            local ok, err = pcall(require, "@neoc/base64")
            assert(not ok and string.find(tostring(err), "embedder declines base64", 1, true))
            assert(package.path == "./virtual/?.luau" and package.cpath == "native/?.so")
            assert(require("nested.module") == "from memory")
            assert(require("allowed") == "native allowed")
            return "worker exercised the embedding policy and sources"
        ]]))
        return assert(worker:await())
    "#,
        )
        .eval_async()
        .await
        .expect("worker obeys the same embedding choices");
    assert_eq!(reply, "worker exercised the embedding policy and sources");
    let decisions = policy.0.lock().unwrap();
    assert!(decisions.iter().any(|d| d.module == "@neoc/base64" && d.site.chunk.contains("thread:worker")));
    assert!(
        decisions
            .iter()
            .any(|d| d.library.as_deref() == Some("native/allowed.so")
                && d.site.chunk.contains("thread:worker"))
    );
    assert_eq!(*loader.0.lock().unwrap(), ["native/allowed.so:luaopen_allowed"]);
}

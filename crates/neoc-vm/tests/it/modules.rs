//! The `require` registry over every module the runtime links.

use neoc_vm::make_engine;
use neoc_vm::mlua::Table;
use neoc_vm::modules::names;
use neoc_vm::{PackageConfig, package};

#[test]
fn every_registered_module_requires_to_a_table() {
    let lua = make_engine().expect("engine");
    let names: Vec<&str> = names().collect();
    assert!(names.contains(&"lib:base64") && names.contains(&"std:time"), "{names:?}");
    for name in names {
        let kind: String = lua
            .load(format!("return type(require({name:?}))"))
            .eval()
            .unwrap_or_else(|e| panic!("require({name:?}) failed: {e}"));
        assert_eq!(kind, "table", "{name}");
    }
}

#[test]
fn an_unknown_module_says_what_was_meant_and_what_exists() {
    let lua = make_engine().expect("engine");
    let err = lua.load(r#"return require("lib:base46")"#).eval::<Table>().expect_err("unknown").to_string();
    assert!(
        err.contains(r#"did you mean "lib:base64"?"#)
            && err.contains("available: lib:")
            && err.contains(", lib:base64,"),
        "{err}"
    );
    let bare = lua.load(r#"return require("base64")"#).eval::<Table>().expect_err("unknown").to_string();
    assert!(bare.contains(r#"did you mean "lib:base64"?"#), "{bare}");
}

#[test]
fn an_allowing_config_offers_only_those() {
    let lua = neoc_vm::make_bare_engine().expect("engine");
    package::install(&lua, &PackageConfig::default().allowing(&["lib:base64"])).expect("install");
    assert!(lua.load(r#"return require("lib:base64")"#).eval::<Table>().is_ok());
    assert!(lua.load(r#"return require("std:time")"#).eval::<Table>().is_err());
}

#[test]
fn built_ins_are_preload_entries_and_a_policy_is_asked_when_one_loads() {
    use neoc_vm::modules::{CallSite, RequirePolicy};
    use std::sync::Arc;

    struct Only(&'static str);
    impl RequirePolicy for Only {
        fn permit(&self, module: &str, _: &CallSite) -> Result<(), String> {
            if module == self.0 { Ok(()) } else { Err(format!("{module} is not allowed")) }
        }
    }
    let config = neoc_vm::PackageConfig::default().policed(Arc::new(Only("lib:base64")));
    let lua = package::make_engine(neoc_vm::Life::new(), &config).expect("engine");
    let kinds: String = lua
        .load(r#"return type(package.preload["lib:json"]) .. type(require("lib:base64"))"#)
        .eval()
        .expect("lookup asks nothing");
    assert_eq!(kinds, "functiontable");
    let error = lua.load(r#"return require("lib:json")"#).eval::<Table>().expect_err("refused").to_string();
    assert!(
        error.contains("permission denied for module \"lib:json\"")
            && error.contains("lib:json is not allowed"),
        "{error}"
    );
    // the entry itself asks too, so it is no way around the policy
    assert!(lua.load(r#"return package.preload["lib:json"]("lib:json")"#).eval::<Table>().is_err());
}

#[test]
fn a_not_found_module_is_reported_as_lua_does_with_what_was_meant() {
    let lua = make_engine().expect("engine");
    let error = lua.load(r#"return require("lib:base46")"#).eval::<Table>().expect_err("unknown").to_string();
    assert!(
        error.contains("module 'lib:base46' not found:\n\tno field package.preload['lib:base46']"),
        "{error}"
    );
}

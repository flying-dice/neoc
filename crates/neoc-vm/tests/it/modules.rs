//! The `require` registry over every module the runtime links.

use neoc_vm::make_engine;
use neoc_vm::mlua::Table;
use neoc_vm::modules::names;
use neoc_vm::{PackageConfig, package};

#[test]
fn every_registered_module_requires_to_a_table() {
    let lua = make_engine().expect("engine");
    let names: Vec<&str> = names().collect();
    assert!(names.contains(&"@neoc/base64") && names.contains(&"@neoc/time"), "{names:?}");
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
    let err = lua.load(r#"return require("@neoc/base46")"#).eval::<Table>().expect_err("unknown").to_string();
    assert!(
        err.contains(r#"did you mean "@neoc/base64"?"#)
            && err.contains("available: @neoc/")
            && err.contains(", @neoc/base64,"),
        "{err}"
    );
    let bare = lua.load(r#"return require("base64")"#).eval::<Table>().expect_err("unknown").to_string();
    assert!(bare.contains(r#"did you mean "@neoc/base64"?"#), "{bare}");
}

#[test]
fn an_allowing_config_offers_only_those() {
    let lua = neoc_vm::make_bare_engine().expect("engine");
    package::install(&lua, &PackageConfig::default().allowing(&["@neoc/base64"])).expect("install");
    assert!(lua.load(r#"return require("@neoc/base64")"#).eval::<Table>().is_ok());
    assert!(lua.load(r#"return require("@neoc/time")"#).eval::<Table>().is_err());
}

#[test]
fn built_ins_are_no_preload_entries_and_a_policy_is_asked_when_one_loads() {
    use neoc_vm::modules::{CallSite, RequirePolicy};
    use std::sync::Arc;

    struct Only(&'static str);
    impl RequirePolicy for Only {
        fn permit(&self, module: &str, _: &CallSite) -> Result<(), String> {
            if module == self.0 { Ok(()) } else { Err(format!("{module} is not allowed")) }
        }
    }
    let config = neoc_vm::PackageConfig::default().policed(Arc::new(Only("@neoc/base64")));
    let lua = package::make_engine(neoc_vm::Life::new(), &config).expect("engine");
    let kinds: String = lua
        .load(r#"return type(package.preload["@neoc/json"]) .. type(require("@neoc/base64"))"#)
        .eval()
        .expect("lookup asks nothing");
    assert_eq!(kinds, "niltable");
    let error = lua.load(r#"return require("@neoc/json")"#).eval::<Table>().expect_err("refused").to_string();
    assert!(
        error.contains("permission denied for module \"@neoc/json\"")
            && error.contains("@neoc/json is not allowed"),
        "{error}"
    );
    // a preload entry of the script's own under the name changes nothing: `@neoc/json` is the resolver's
    let shadowed = r#"package.preload["@neoc/json"] = function() return {} end return require("@neoc/json")"#;
    assert!(lua.load(shadowed).eval::<Table>().is_err());
}

#[test]
fn a_former_name_is_reported_as_lua_does_with_its_new_name() {
    let lua = make_engine().expect("engine");
    let error = lua.load(r#"return require("lib:base64")"#).eval::<Table>().expect_err("gone").to_string();
    assert!(
        error.contains(
            "module 'lib:base64' not found:\n\tno field package.preload['lib:base64'] — lib:base64 is now @neoc/base64"
        ),
        "{error}"
    );
}

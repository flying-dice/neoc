//! `@neoc/yaml` in an app VM (story 039 of neoc's requirements, criterion 8): the catalog offers it as one row, a declaring
//! app that has not been granted it is held back, and an app granted it can read and write YAML. The built-in opens no
//! file, network or process, so the grant is the only gate.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use neoc_vm::PackageConfig;
use neocloud_domain::apis;
use neocloud_sandbox::sandboxed_engine;

/// What `script` returns in an app VM granted `granted`.
fn run_in_app(granted: &[&str], script: &str) -> Result<String, String> {
    let deadline = Arc::new(AtomicU64::new(0));
    let config = PackageConfig::default().allowing(granted);
    let (lua, _life) = sandboxed_engine(&config, 8 << 20, &deadline).map_err(|error| error.to_string())?;
    lua.load(script).set_name("app.luau").eval::<String>().map_err(|error| error.to_string())
}

const ROUND_TRIP: &str = r#"
    local yaml = require("@neoc/yaml")
    local text = assert(yaml.encode({ name = "app", description = "Key: value # not a comment" }))
    local back = assert(yaml.decode_string(text))
    return text .. back.name .. "|" .. back.description
"#;

#[test]
fn the_catalog_offers_yaml_and_a_manifest_may_declare_it() {
    assert!(apis::is_offered("@neoc/yaml"));
    assert_eq!(apis::kind("@neoc/yaml"), "neoc");
    assert_eq!(apis::canonical("@NEOC/yaml"), "@neoc/yaml");
    assert!(apis::check_declared(&["@neoc/yaml".to_owned()]).is_ok());
    assert!(apis::check_offered(&["@neoc/yaml".to_owned()]).is_ok());
}

#[test]
fn a_declared_yaml_exceeds_a_grant_that_lacks_it() {
    let declared = vec!["@neoc/yaml".to_owned()];
    assert_eq!(apis::exceeding(&declared, &BTreeSet::new()), ["@neoc/yaml"]);
    assert!(apis::exceeding(&declared, &BTreeSet::from(["@neoc/yaml".to_owned()])).is_empty());
}

#[test]
fn an_app_granted_yaml_reads_and_writes_it() {
    let seen = run_in_app(&["@neoc/yaml"], ROUND_TRIP).unwrap();
    assert_eq!(
        seen,
        "description: \"Key: value # not a comment\"\nname: app\napp|Key: value # not a comment"
    );
}

#[test]
fn an_app_not_granted_yaml_is_refused_by_name() {
    for granted in [&[][..], &["@neoc/json", "@neoc/time"][..]] {
        let error = run_in_app(granted, ROUND_TRIP).unwrap_err();
        assert!(error.contains("@neoc/yaml"), "{error}");
    }
}

//! Lute's native modules (every `@lute/*` name in [`LUTE`]) are linked into every node through `neoc-vm`, but an app VM
//! offers only the modules it is granted, and the grantable modules are the platform's catalog (`apis::OFFERED`), which
//! names one of them, `@lute/crypto`, and `Vm::load` serves that itself as its digests only (`check_required`, tested
//! in the sandbox, and by the spec's story 039). The engine is never told to offer an `@lute/*` module: an app can never
//! `require` the others, so it can never end the node with `@lute/process`'s `exit`, open a listener or an outbound
//! connection with `@lute/net`, start a child VM with `@lute/vm`, or probe the node's disk with `@lute/luau`'s
//! `resolveModule`.
//!
//! The engine is checked as [`sandboxed_engine`] builds it, with neoc's own `require`: that is where the grant holds.
//! (`Vm::load` then wraps `require` for yielding modules, which cannot resolve a path from inside its async call at all
//! today; the grant must not depend on that.)

use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use neoc_vm::PackageConfig;
use neocloud_sandbox::sandboxed_engine;

/// Every native module neoc links at `@lute`, by the name a script requires it by.
const LUTE: &[&str] = &[
    "@lute/net",
    "@lute/net/client",
    "@lute/net/server",
    "@lute/vm",
    "@lute/luau",
    "@lute/task",
    "@lute/crypto",
    "@lute/fs",
    "@lute/io",
    "@lute/time",
    "@lute/process",
    "@lute/system",
];

/// What `require(name)` gives an app VM's engine built for an app granted `granted`, as `Vm::load` builds it.
fn require_in_app(granted: Option<&[&str]>, name: &str) -> Result<String, String> {
    let deadline = Arc::new(AtomicU64::new(0));
    let config =
        granted.map_or_else(PackageConfig::default, |granted| PackageConfig::default().allowing(granted));
    let (lua, _life) = sandboxed_engine(&config, 8 << 20, &deadline).map_err(|error| error.to_string())?;
    lua.load(format!("return type(require({name:?}))"))
        .set_name("app.luau")
        .eval::<String>()
        .map_err(|error| error.to_string())
}

#[test]
fn an_app_granted_nothing_cannot_load_lutes_native_modules() {
    for module in LUTE {
        let error = require_in_app(Some(&[]), module).unwrap_err();
        assert!(error.contains(module), "{module}: {error}");
    }
}

#[test]
fn an_app_granted_platform_modules_still_cannot_load_lutes_native_modules() {
    assert_eq!(require_in_app(Some(&["@neoc/json"]), "@neoc/json").as_deref(), Ok("table"));
    for module in LUTE {
        let error = require_in_app(Some(&["@neoc/json", "@neoc/time", "@neoc/task"]), module).unwrap_err();
        assert!(error.contains(module), "{module}: {error}");
    }
}

#[test]
fn lutes_native_modules_are_linked_here_so_the_refusal_is_the_grant() {
    // Without an offered-module list the engine offers every module it links: each `@lute/*` module is there, so the
    // refusals above come from the grant, not from a module that is missing.
    for module in LUTE {
        assert_eq!(require_in_app(None, module).as_deref(), Ok("table"), "{module}");
    }
}

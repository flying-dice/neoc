//! The modules of the runtime, required as `@neoc/<name>`: those of `neoc-vm-std` mirror the Rust standard library,
//! those of the `neoc-vm-lib-*` crates are gap-fillers and neoc's own. A script reaches a module only through
//! `require("@neoc/<name>")`; there is no ambient global. A crate the runtime does not carry is a native module
//! (design 007).
//!
//! The registry (`names`, `build`) is `neoc-vm-core`'s. A module appears in it by
//! existing: writing `#[mlua_ir::module("@neoc/base64")] pub mod base64 { ... }` registers it. What a new module needs
//! in this crate is its own crate (`neoc-vm-std` or `neoc-vm-lib-<module>`) among the dependencies,
//! and a `pub use` of it below, which is what links it.

/// The gap-fillers (formerly `lib:*`): the modules of the `neoc-vm-lib-*` crates, under the paths they had.
pub mod lib {
    pub use neoc_vm_lib_archive as archive;
    pub use neoc_vm_lib_args as args;
    pub use neoc_vm_lib_base64 as base64;
    pub use neoc_vm_lib_cache as cache;
    pub use neoc_vm_lib_chrono as chrono;
    pub use neoc_vm_lib_compile as compile;
    pub use neoc_vm_lib_compress as compress;
    pub use neoc_vm_lib_crypto as crypto;
    pub use neoc_vm_lib_csv as csv;
    pub use neoc_vm_lib_diff as diff;
    pub use neoc_vm_lib_glob as glob;
    pub use neoc_vm_lib_hash as hash;
    pub use neoc_vm_lib_hex as hex;
    pub use neoc_vm_lib_hmac as hmac;
    pub use neoc_vm_lib_html as html;
    pub use neoc_vm_lib_http as http;
    pub use neoc_vm_lib_ini as ini;
    pub use neoc_vm_lib_json as json;
    pub use neoc_vm_lib_log as log;
    pub use neoc_vm_lib_mime as mime;
    pub use neoc_vm_lib_pkey as pkey;
    pub use neoc_vm_lib_random as random;
    pub use neoc_vm_lib_regex as regex;
    pub use neoc_vm_lib_semver as semver;
    pub use neoc_vm_lib_tempfile as tempfile;
    pub use neoc_vm_lib_template as template;
    pub use neoc_vm_lib_test as test;
    pub use neoc_vm_lib_text as text;
    pub use neoc_vm_lib_tracing as tracing;
    pub use neoc_vm_lib_unicode as unicode;
    pub use neoc_vm_lib_url as url;
    pub use neoc_vm_lib_vcr as vcr;
    pub use neoc_vm_lib_websocket as websocket;
    pub use neoc_vm_lib_yaml as yaml;
}
/// `@lute/*`: Lute's native modules, one `neoc-vm-lute-<module>` crate each, reached by Luau's require-by-string
/// (`require("@lute/process")`). Their registry is `neoc-vm-core`'s `lute`.
pub mod lute {
    pub use neoc_vm_lute_crypto as crypto;
    pub use neoc_vm_lute_fs as fs;
    pub use neoc_vm_lute_io as io;
    pub use neoc_vm_lute_luau as luau;
    pub use neoc_vm_lute_net as net;
    pub use neoc_vm_lute_process as process;
    pub use neoc_vm_lute_system as system;
    pub use neoc_vm_lute_task as task;
    pub use neoc_vm_lute_time as time;
    pub use neoc_vm_lute_vm as vm;
}
/// The modules that mirror Rust's standard library (formerly `std:*`): those of `neoc-vm-std`, under the paths they had.
pub mod std {
    pub use neoc_vm_std::*;
}

pub use neoc_vm_core::modules::{
    ALIAS, CallSite, Hint, NotFound, RequirePolicy, build, canonical, closest, is_scoped, names, policy,
    renamed, unknown_module,
};

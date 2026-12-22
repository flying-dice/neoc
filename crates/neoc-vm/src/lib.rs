//! neoc's Lua runtime on mlua-ir: each module is written once in plain Rust, and its types, docs and errors are
//! read from that Rust (`mlua_ir::schema()`), so the declarations cannot drift from the code.
//!
//! This crate is the runtime as a whole, and what an embedder depends on: `neoc-vm-core` is the engine, the
//! lifecycle and the scheduler, and the `@neoc/*` modules live in `neoc-vm-std` and `neoc-vm-lib-*`. This
//! crate depends on them all, so that every module is linked (its `inventory`
//! registration is in the program) and offers their paths as they were: [`make_engine`], [`modules`], [`lifecycle`]
//! and the rest of the core, and [`declarations`], the schema of the modules linked and its `.d.ts`. The luau-lsp type
//! definitions are generated from that schema outside the runtime, by `tooling/neoc-types`.

pub mod declarations;
pub mod modules;

pub use neoc_vm_core::{
    Life, VM_THREAD_STACK, WorkerEngineFn, install_runtime_state, keep_source, lifecycle, load_source,
    luau_require, lute, make_bare_engine, make_engine, make_engine_in, package, report, resolve, scheduler,
    set_worker_engine, worker_engine,
};

/// The `mlua` this crate is built on, re-exported so an embedder names the one binding the engine speaks.
pub use neoc_vm_core::mlua;
/// mlua-ir, re-exported: the schema (`mlua_ir::schema`) is the API's description.
pub use neoc_vm_core::mlua_ir;

pub use neoc_vm_core::PackageConfig;
pub use neoc_vm_std::{exit, kill_processes, set_exit_hook};

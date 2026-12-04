//! neoc's Lua runtime on mlua-ir: each module is written once in plain Rust, and its types, docs and errors are
//! read from that Rust (`mlua_ir::schema()`), so the declarations cannot drift from the code.
//!
//! This crate is the runtime as a whole, and what an embedder depends on: `neoc-vm-core` is the engine, the
//! lifecycle and the scheduler, and the modules live in `neoc-vm-std` (`std:*`), `neoc-vm-lib-*` (`lib:*`) and
//! `neoc-vm-vnd-*` (`vnd:*`). This crate depends on them all, so that every module is linked (its `inventory`
//! registration is in the program) and offers their paths as they were: [`make_engine`], [`modules`], [`lifecycle`]
//! and the rest of the core, and [`declarations`], which writes the `.d.luau` / `.d.ts` files from the modules
//! linked.

pub mod declarations;
pub mod modules;

pub use neoc_vm_core::{
    Life, VM_THREAD_STACK, WorkerEngineFn, engine, host, install_runtime_state, lifecycle, load_source,
    make_bare_engine, make_engine, make_engine_in, make_engine_with, package, panics, prepare_script, resolve, scheduler,
    script_env, set_worker_engine, worker_engine,
};

/// The `mlua` this crate is built on, re-exported so an embedder names the one binding the engine and the hooks in
/// [`lifecycle`] speak.
pub use neoc_vm_core::mlua;
/// mlua-ir, re-exported: the schema (`mlua_ir::schema`) is the API's description.
pub use neoc_vm_core::mlua_ir;

pub use neoc_vm_core::PackageConfig;
pub use neoc_vm_std::{exit, kill_processes, set_exit_hook};

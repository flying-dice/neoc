//! The core of neoc's Lua runtime on mlua-ir: the engine, the lifecycle of what a script starts, the scheduler, the
//! host that makes every module call a traced one, and the helpers the modules share. It declares no
//! module: `neoc-vm-std` and `neoc-vm-lib-*` do, and `neoc-vm` links them all.
//!
//! - [`make_engine`] gives a ready VM; [`package`] is its `package` and `require`, and [`modules`] the registry of the
//!   built-in modules they offer; [`lifecycle`] is what a script starts and how its async host functions run;
//!   [`host`] makes every module call a traced one.
//! - [`scheduler`] runs a script's tasks (`@neoc/task`); [`panics`] ends a host function's panic as an error of the
//!   call that reached it.
//! - [`osstr`], [`byte_stream`], [`child_exit`], [`command_options`], [`log_sink`] and [`random`] are what the
//!   modules share.

pub mod byte_stream;
pub mod child_exit;
pub mod command_options;
pub mod engine;
pub mod host;
pub mod lifecycle;
pub mod limits;
pub mod log_sink;
pub mod luau_require;
pub mod lute;
pub mod modules;
mod moved;
pub mod osstr;
pub mod package;
pub mod panics;
pub mod random;
pub mod report;
pub mod resolve;
pub mod scheduler;
pub mod span;
mod suspending;
#[cfg(unix)]
mod threads;
mod tune;

pub use engine::{
    WorkerEngineFn, install_runtime_state, load_source, make_bare_engine, make_engine, make_engine_in,
    make_read_only, set_worker_engine, worker_engine,
};
pub use lifecycle::{Life, VM_THREAD_STACK};
pub use package::PackageConfig;

/// `inventory`, re-exported for the crates that submit a [`lute::LuteModule`].
pub use inventory;
/// The `mlua` this crate is built on, re-exported so an embedder names the one binding the engine speaks.
pub use mlua;
/// mlua-ir, re-exported: the schema (`mlua_ir::schema`) is the API's description.
pub use mlua_ir;

/// Remembers the source of a chunk, so that a function of it can be moved to other threads.
pub use neoc_moved::keep_source;

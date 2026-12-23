//! The host's threads, lent to the async runtime a module brings. With them the module's runtime needs none of its own:
//! what waits in one module and goes on in another stays on one thread, and there are as many threads as the machine has
//! cores, whatever the number of modules.

use core::ffi::{c_int, c_void};

/// The Lua registry key of the host's `*const` [`Threads`], a light userdata. It is valid as long as the process.
pub const THREADS: &str = "neoc.threads";

/// Goes on with a `job`, once. It does not unwind.
pub type Job = unsafe extern "C" fn(job: *mut c_void);
/// Has the runtime look at what its descriptor says and at its timers, without waiting. The nanoseconds until it is to be
/// called again whatever the descriptor says: [`NEVER`] for no timer. It does not unwind, and is never called twice at once.
pub type Turn = unsafe extern "C" fn(runtime: *mut c_void) -> u64;
/// See [`Turn`].
pub const NEVER: u64 = u64::MAX;

/// What a host does for a module's runtime. Each function may be called from any thread.
#[repr(C)]
pub struct Threads {
    /// Whether there are threads to lend, asked on a thread that runs a script. Not 0: they are lent for good.
    pub ready: unsafe extern "C" fn() -> c_int,
    /// Has `run` called with `job` by one of the threads, never by this call. When `yields` is not 0, after what is ready
    /// already.
    pub run: unsafe extern "C" fn(job: *mut c_void, run: Job, yields: c_int),
    /// Calls `run` with `job` now, on this thread, which may be kept for long: the others take over its work.
    pub block: unsafe extern "C" fn(job: *mut c_void, run: Job),
    /// Calls `turn` with `runtime` now and whenever the descriptor `fd` is readable, for good. 0 if it cannot.
    pub watch: unsafe extern "C" fn(fd: c_int, runtime: *mut c_void, turn: Turn) -> c_int,
}

//! The ABI string of neoc's native modules: `neoc-module/<interface> luau/<release> mlua/<version>`.
//!
//! A native module is built against one mlua (whose data layout it shares with the host) and one Luau (whose C API
//! it calls through the host's symbols). The module exports [`SYMBOL`], a function returning this string as it was
//! when the module was built; the host refuses a module whose string differs from its own. The host (`neoc-native`)
//! and the SDK (`neoc-module`) both take the string from here, and it is read from `Cargo.lock` by the build script.

/// The ABI string of this build.
pub const ABI: &str = env!("NEOC_ABI");

/// The version of mlua this build is made with: what a module's own `mlua` dependency is pinned to, exactly.
pub const MLUA: &str = env!("NEOC_MLUA");

/// The symbol a native module exports: `extern "C" fn() -> *const c_char`, a NUL-terminated copy of [`ABI`].
pub const SYMBOL: &str = "neoc_module_abi";

/// [`ABI`] with the NUL a C string ends in.
pub const ABI_NUL: &str = concat!(env!("NEOC_ABI"), "\0");

/// The Lua registry key under which the host publishes mlua's array metatable: the table that marks a Lua table
/// built from a sequence (a JSON `[]`, say) as an array even when it is empty.
///
/// mlua keeps that metatable under a registry key that is the address of a static in mlua itself, and a module links
/// its own copy of mlua, so the host's arrays and the module's carry different metatables and neither recognises the
/// other's. The registry is the one place both see: a module that must tell an empty array from an empty table
/// compares a table's metatable, by identity, with its own `array_metatable()` and with the value under this key.
pub const ARRAY_METATABLE: &str = "neoc.array_metatable";

/// The Lua registry key under which the host publishes `suspending(start, poll, cancel?)`, which makes a Lua function
/// that waits as neoc's own async functions do: the thread that calls it is suspended, and the others go on.
///
/// - `start(...)` gives `true, state` for one call from its arguments.
/// - `poll(waker, state)` goes on with the call. It returns `true` and the results, or `false` once it has arranged for
///   the waker to be woken; it is asked again after that. `waker` is a light userdata, a `*const` [`Waker`] that is
///   valid until `poll` returns: what is to be kept is a clone.
/// - `cancel(state)` is called when the wait is let go of before it finished, unless the engine has gone too.
///
/// `start` and `poll` return `nil, error` for what the call is to raise, which is raised unchanged.
pub const SUSPENDING: &str = "neoc.suspending";

pub mod threads;
pub mod waker;
pub use threads::{THREADS, Threads};
pub use waker::Waker;

/// The Lua registry key under which the host publishes `moved(f)`: a function that Rust may call from any of its
/// threads, as a light userdata, a `*const` [`Moved`], and a second value that keeps it there until it has been read
/// out. Its `data` is then the caller's, to be dropped.
///
/// Each thread that calls it runs it in a VM other than the script's, so that calls run at the same time. What the
/// function captured goes with it as in a Rust `move` closure: a value that cannot change is copied, a module is
/// required there, an object that may be shared is shared ([`SHARE`]). Anything else is refused here, by name.
pub const MOVED: &str = "neoc.moved";

/// The Lua registry key that is `true` in a VM whose memory has no limit. A module may then ask Luau for memory without
/// guarding each time against an error, as mlua does in a VM of its own.
pub const FREE: &str = "neoc.free";

/// The method of an object that gives it to other VMs: `object:__share()` calls the function under the Lua registry key
/// [`SHARED`], or raises for an object that only one thread may use.
pub const SHARE: &str = "__share";

/// The Lua registry key of `shared(at)`, which takes a [`Shared`] from the address it is given, a light userdata. A
/// script cannot reach it, so what it is given is always an object's own.
pub const SHARED: &str = "neoc.moved.shared";

/// The Lua registry key of a list of functions, in the VMs that threads take turns in and no other. Each is called once,
/// before the thread leaves the VM: a module puts one in when it has something that only the thread that made it may
/// use, and lets go of that there.
pub const LEAVING: &str = "neoc.moved.leaving";

/// What a coroutine waits with, from whoever resumes it: the thread data of the coroutine while it runs, and null
/// otherwise. A call that waits asks what it waits for with `waker`; until that is done it sets `waits` and yields nothing,
/// and it asks again when the coroutine is resumed, with nothing.
///
/// Where there is none, a call that waits is neoc's scheduler's: [`SUSPENDING`].
#[repr(C)]
pub struct Drive {
    /// [`MARK`]: a host may have other uses for the thread data of a coroutine of its own.
    pub mark: usize,
    /// Valid until the coroutine is back. Null when the wait is given up: the call lets go of what it waits for and
    /// raises [`GIVEN_UP`], so that the script puts in order what it has open. Whatever waits after that yields for good.
    pub waker: *const Waker,
    /// Whether it was a call that waits that yielded; without a `waker`, whether the script was told.
    pub waits: core::cell::Cell<bool>,
}

impl Drive {
    /// What the thread data of the running coroutine is, if it is one of these.
    ///
    /// # Safety
    /// `data` is null, or the address of something at least a word long that nothing else looks at until the coroutine is
    /// back.
    #[allow(unsafe_code)]
    #[must_use]
    pub unsafe fn at<'a>(data: *mut core::ffi::c_void) -> Option<&'a Self> {
        // SAFETY: as the caller promises; a `Drive` begins with its mark.
        unsafe { (!data.is_null() && *data.cast::<usize>() == MARK).then(|| &*data.cast()) }
    }
}

/// What is raised where a script waits, once whoever called it does not want the answer any more.
pub const GIVEN_UP: &str = "given up: nobody waits for the answer any more";

/// What is raised where a script waits when another coroutine resumes it.
pub const NOT_YOURS: &str = "it waits: only what it waits for can go on with it";

/// The first word of a [`Drive`].
pub const MARK: usize = 0x6e65_6f63;

/// Any VM: one that no other thread is in.
pub const ANY: usize = usize::MAX;

/// What [`Moved::enter`] runs: given its `arg`, the VM's state, the function as a reference in that state's registry,
/// and which VM it is. It neither raises nor unwinds.
pub type Body = unsafe extern "C" fn(
    arg: *mut core::ffi::c_void,
    state: *mut core::ffi::c_void,
    function: core::ffi::c_int,
    vm: usize,
);
/// Told why a VM could not be entered: UTF-8, valid until it returns.
pub type Told = unsafe extern "C" fn(arg: *mut core::ffi::c_void, text: *const u8, len: usize);

/// [`Moved::enter`] ran its `body`.
pub const ENTERED: core::ffi::c_int = 0;
/// [`Moved::enter`] called `told` instead.
pub const FAILED: core::ffi::c_int = 1;
/// [`Moved::enter`] did nothing: another thread is in that VM.
pub const TAKEN: core::ffi::c_int = 2;

/// A function that was moved: see [`MOVED`]. Everything in it may be called from any thread.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Moved {
    /// What the functions are given.
    pub data: *const core::ffi::c_void,
    /// Gives the `data` of another owner, to be dropped in turn.
    pub clone: unsafe extern "C" fn(*const core::ffi::c_void) -> *const core::ffi::c_void,
    /// Lets go of a `data`.
    pub drop: unsafe extern "C" fn(*const core::ffi::c_void),
    /// Runs `body` in the VM `vm`, or in one that is free for [`ANY`]. It never waits for a `vm` by number: the answer is
    /// [`ENTERED`], [`FAILED`] or [`TAKEN`].
    pub enter: unsafe extern "C" fn(
        data: *const core::ffi::c_void,
        vm: usize,
        body: Body,
        told: Told,
        arg: *mut core::ffi::c_void,
    ) -> core::ffi::c_int,
    /// Runs `body` in the VM `vm` once, with no function (0): now if nobody is in it, else by whoever is, before they leave.
    /// Not at all if the VM is gone by then: what `arg` has is then leaked.
    pub later: unsafe extern "C" fn(
        data: *const core::ffi::c_void,
        vm: usize,
        body: Body,
        arg: *mut core::ffi::c_void,
    ),
}

/// An object several VMs have: see [`SHARE`]. Each function may be called from any thread.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Shared {
    /// What the functions are given.
    pub data: *const core::ffi::c_void,
    /// Lets go of a `data`.
    pub drop: unsafe extern "C" fn(*const core::ffi::c_void),
    /// Pushes an object of the state for it, or raises. Called on a stack with room for it.
    pub open: unsafe extern "C-unwind" fn(state: *mut core::ffi::c_void, data: *const core::ffi::c_void),
}

/// How many containers a value may nest, in both directions, for neoc and the modules it loads: one under
/// `serde_json`'s parse limit (it reads 127 levels back and refuses 128), so whatever one side writes the other reads.
/// `@neoc/json`'s `MAX_DEPTH` is this number. A module refuses a value nested deeper, and a table that contains itself,
/// instead of overflowing.
pub const MAX_DEPTH: usize = 127;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_string_names_the_interface_and_both_versions() {
        assert!(ABI.starts_with("neoc-module/2 luau/"), "{ABI}");
        assert!(!ABI.contains("unknown"), "{ABI}");
        assert!(ABI.ends_with(&format!("mlua/{MLUA}")), "{ABI}");
        assert_eq!(ABI_NUL.trim_end_matches('\0'), ABI);
    }
}

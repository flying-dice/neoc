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
/// - `cancel(state)` is called once after the wait is let go of before it finished, unless the engine has gone too: at
///   once when its thread is closed, and otherwise (its thread was collected, say) by the time a module's next call starts.
///
/// `start` and `poll` return `nil, error` for what the call is to raise, which is raised unchanged.
pub const SUSPENDING: &str = "neoc.suspending";

/// A [`std::task::Waker`] in a layout C fixes, since a module may be built by another Rust compiler than its host.
/// Each function may be called from any thread. `data` belongs to whoever made it, and none of them unwinds.
#[repr(C)]
pub struct Waker {
    /// What the functions are given.
    pub data: *const core::ffi::c_void,
    /// Gives the `data` of another waker for the same wait, which has to be dropped in turn.
    pub clone: unsafe extern "C" fn(*const core::ffi::c_void) -> *const core::ffi::c_void,
    /// Has the wait asked again. Waking one that is over, or more than once, does nothing.
    pub wake: unsafe extern "C" fn(*const core::ffi::c_void),
    /// Lets go of a `data` that `clone` gave.
    pub drop: unsafe extern "C" fn(*const core::ffi::c_void),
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
        assert!(ABI.starts_with("neoc-module/1 luau/"), "{ABI}");
        assert!(!ABI.contains("unknown"), "{ABI}");
        assert!(ABI.ends_with(&format!("mlua/{MLUA}")), "{ABI}");
        assert_eq!(ABI_NUL.trim_end_matches('\0'), ABI);
    }
}

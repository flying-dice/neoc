//! What a native neoc module needs from `NeoC`, at the `NeoC` version it is built for: the ABI it declares, the facts it
//! must agree with neoc on, the mlua and mlua-ir it is built with, and (behind features) the shared pieces every module
//! would otherwise copy. See the README for the whole path from `cargo new` to `require`.
//!
//! ```ignore
//! use neoc_module::{mlua, mlua_ir};
//!
//! #[mlua_ir::module("my_lib")]
//! mod api {
//!     /// `a` plus `b`.
//!     ///
//!     /// ```luau
//!     /// assert(my_lib.add(1, 2) == 3)
//!     /// ```
//!     pub fn add(a: f64, b: f64) -> f64 {
//!         a + b
//!     }
//! }
//!
//! neoc_module::module!(my_lib, api);
//! ```
//!
//! [`module!`] makes the library a module neoc loads (`luaopen_my_lib`), with the one thing neoc asks of it on top:
//! a `neoc_module_abi` function that says which neoc, Luau and mlua the library was built for, so a library built for
//! another is refused with both versions named instead of failing in the middle of a call. A plain mlua module without
//! mlua-ir writes `#[mlua::lua_module]` and [`abi!`] itself.
//!
//! - [`mlua`] and [`mlua_ir`] are re-exported: a module depends on this crate alone, and mlua-ir's macros find
//!   themselves through it, so one pin keeps the three at one `NeoC` version.
//! - Feature `module`: mlua's module mode, for the shipped library (Luau comes from the neoc that loads it).
//! - Feature `serde`: [`serde`](crate::serde), a Lua ⇄ serde bridge on the raw Lua stack.
//! - Feature `testing`: [`testing`](crate::testing), the unit-test helpers every module repository uses.

// mlua-ir's macros write their paths from `::neoc_module::mlua_ir` in a crate that has no mlua-ir of its own, this one
// included (its tests).
extern crate self as neoc_module;

pub use mlua;
pub use mlua_ir;

/// The ABI string this module is built for: what `neoc_module_abi` returns.
pub use neoc_abi::ABI;

/// The registry key of the host's array metatable: `lua.named_registry_value::<Option<Table>>(ARRAY_METATABLE)` in a
/// module gives the metatable neoc's own arrays carry, which differs from the module's `lua.array_metatable()`
/// because each links its own mlua.
pub use neoc_abi::ARRAY_METATABLE;

/// How many containers a value may nest, in both directions: neoc's own limit (`@neoc/json`'s `MAX_DEPTH`), which is
/// what `serde_json` reads back. A module refuses a value nested deeper, and a table that contains itself, instead of
/// overflowing.
pub use neoc_abi::MAX_DEPTH;

/// [`ARRAY_METATABLE`] as a C string, for `lua_getfield`.
const ARRAY_METATABLE_C: &std::ffi::CStr = c"neoc.array_metatable";

/// Pushes the array marker, the metatable neoc publishes under [`ARRAY_METATABLE`], onto the stack of `state`: a
/// decoder sets it on the arrays it builds, so an empty one is still an array, and an encoder compares a table's
/// metatable with it. The neoc of this version always publishes it (`testing::lua` does too); a state without it
/// gets `nil`, which marks nothing.
///
/// # Safety
///
/// `state` is a running Lua state (inside `Lua::exec_raw`) with room for one more value.
#[allow(unsafe_code)] // a raw Lua C API call: the bridge's decoders and encoders work on the raw stack
pub unsafe fn push_array_metatable(state: *mut mlua::ffi::lua_State) {
    // SAFETY: as the caller promises; the key is a NUL-terminated string.
    unsafe { mlua::ffi::lua_getfield(state, mlua::ffi::LUA_REGISTRYINDEX, ARRAY_METATABLE_C.as_ptr()) };
}

// a waker from the host crosses as a C struct behind a light userdata, and becomes a `std::task::Waker`
#[allow(unsafe_code)]
pub mod wait;

// a moved function crosses as a C struct, and Lua values are kept between two visits of a VM
#[allow(unsafe_code)]
pub mod moved;

// The Lua-serde bridge reads and writes the raw Lua stack through mlua::ffi; each block says why. A Lua number is an
// f64 and a stack index a c_int: its conversions are guarded where they are made (integers only within EXACT, size
// hints capped at 2^16, array lengths read from a Luau table, which a c_int indexes).
#[cfg(feature = "serde")]
#[allow(
    unsafe_code,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub mod serde;

// test helpers for module repositories: a failed check panics, as an assertion does
#[cfg(feature = "testing")]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::missing_panics_doc)]
pub mod testing;
pub mod threads;

/// Exports `neoc_module_abi`, which tells neoc what the library was built for. Once per library; [`module!`] writes
/// it for a module built with mlua-ir.
#[macro_export]
macro_rules! abi {
    () => {
        // SAFETY: the symbol is a plain function that returns a static C string
        #[unsafe(no_mangle)]
        pub extern "C" fn neoc_module_abi() -> *const ::std::os::raw::c_char {
            $crate::ABI_C.as_ptr().cast()
        }
    };
}

/// Has this module's mlua ask Luau for memory as the host's does: without a guard where the VM has no limit.
///
/// # Errors
/// The registry cannot be read: out of memory.
#[doc(hidden)]
pub fn prepare(lua: &mlua::Lua) -> mlua::Result<()> {
    let free: Option<bool> = lua.named_registry_value(neoc_abi::FREE)?;
    #[cfg(feature = "module")]
    lua.skip_memory_check(free == Some(true));
    threads::note(lua)?;
    let _ = free;
    Ok(())
}

/// The module: `neoc_module::module!(<name>, <api>);` after `#[mlua_ir::module("<name>")] mod <api> { ... }`.
///
/// - `pub fn <name>(lua: &Lua) -> mlua::Result<Table>`: the module's table, as `require("<name>")` returns it (for
///   the unit tests and benches, which embed Luau).
/// - `pub fn schema() -> mlua_ir::ir::Ir`, without the crate's `module` feature (tests and declaration builds only,
///   never the shipped library): what `types/<name>.d.luau` is generated from.
/// - With the crate's `module` feature: `luaopen_<name>`, the entry neoc's `require` calls, and [`abi!`].
/// - In the crate's unit tests (`cargo test --lib` without the `module` feature, with neoc-module-spec as a
///   dev-dependency): two tests, that `types/<name>.d.luau` is what the schema generates
///   ([`testing::assert_declarations_current`], `NEOC_REGENERATE=1` writes it) and that every function has a
///   ```` ```luau ```` example that runs ([`testing::run_doc_examples`]).
///
/// The crate's own features decide: its `module` feature must turn on `neoc-module/module`.
#[macro_export]
macro_rules! module {
    ($name:ident, $api:ident) => {
        /// The module's table, as `require` returns it.
        pub fn $name(lua: &$crate::mlua::Lua) -> $crate::mlua::Result<$crate::mlua::Table> {
            $crate::prepare(lua)?;
            $api::__mlua_ir_install(lua)
        }

        /// The module's schema, from which its declarations are generated. Not part of the shipped library.
        #[cfg(not(feature = "module"))]
        pub fn schema() -> $crate::mlua_ir::ir::Ir {
            $crate::mlua_ir::schema(env!("CARGO_PKG_VERSION"))
        }

        /// The entry neoc's `require` calls.
        #[cfg(feature = "module")]
        #[unsafe(export_name = concat!("luaopen_", stringify!($name)))]
        unsafe extern "C-unwind" fn __neoc_module_luaopen(
            state: *mut $crate::mlua::lua_State,
        ) -> ::std::os::raw::c_int {
            // SAFETY: neoc calls the entry with its running state, as for any Lua C module.
            unsafe { $crate::mlua::Lua::entrypoint1(state, $name) }
        }

        #[cfg(feature = "module")]
        $crate::abi!();

        $crate::__standard_tests!($name);
    };
}

/// The tests every module runs, which [`module!`] adds to the crate's unit tests (`cargo test --lib`, with the crate's
/// `module` feature off) when this crate's `testing` feature is on, as neoc-module-spec, a module's dev-dependency,
/// turns it on: `types/<name>.d.luau` is what the schema generates, and every function has a doc example that runs.
#[cfg(feature = "testing")]
#[doc(hidden)]
#[macro_export]
macro_rules! __standard_tests {
    ($name:ident) => {
        #[cfg(all(test, not(feature = "module")))]
        mod __neoc_module_tests {
            #[test]
            fn the_declarations_are_the_ones_the_schema_generates() {
                $crate::testing::assert_declarations_current(
                    &super::schema(),
                    concat!("types/", stringify!($name), ".d.luau"),
                );
            }

            #[test]
            fn every_function_has_a_doc_example_and_every_example_runs() {
                $crate::testing::run_doc_examples(&super::schema(), super::$name);
            }
        }
    };
}

/// Without the `testing` feature there are no standard tests to add.
#[cfg(not(feature = "testing"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __standard_tests {
    ($name:ident) => {};
}

/// [`ABI`] with its NUL, for `neoc_module_abi` to return.
#[doc(hidden)]
pub const ABI_C: &str = neoc_abi::ABI_NUL;

#[cfg(test)]
mod tests {
    #[test]
    fn the_array_metatable_key_is_the_hosts() {
        assert_eq!(super::ARRAY_METATABLE_C.to_str(), Ok(super::ARRAY_METATABLE));
    }
}

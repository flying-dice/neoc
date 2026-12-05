//! The one line a native neoc module adds to a plain mlua module. See the README for the whole path from
//! `cargo new` to `require`.
//!
//! ```ignore
//! use mlua::prelude::*;
//!
//! #[mlua::lua_module]
//! pub fn my_lib(lua: &Lua) -> LuaResult<LuaTable> {
//!     let exports = lua.create_table()?;
//!     exports.set("add", lua.create_function(|_, (a, b): (f64, f64)| Ok(a + b))?)?;
//!     Ok(exports)
//! }
//!
//! neoc_module::abi!();
//! ```
//!
//! `#[mlua::lua_module]` is what makes the module (`luaopen_my_lib`). [`abi!`] adds the one thing neoc asks of it: a
//! `neoc_module_abi` function that says which neoc, Luau and mlua the library was built for, so a library built for
//! another is refused with both versions named instead of failing in the middle of a call.

/// The ABI string this module is built for: what `neoc_module_abi` returns.
pub use neoc_abi::ABI;

/// The registry key of the host's array metatable: `lua.named_registry_value::<Option<Table>>(ARRAY_METATABLE)` in a
/// module gives the metatable neoc's own arrays carry, which differs from the module's `lua.array_metatable()`
/// because each links its own mlua.
pub use neoc_abi::ARRAY_METATABLE;

/// Exports `neoc_module_abi`, which tells neoc what the library was built for. Once per library.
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

/// [`ABI`] with its NUL, for `neoc_module_abi` to return.
#[doc(hidden)]
pub const ABI_C: &str = neoc_abi::ABI_NUL;

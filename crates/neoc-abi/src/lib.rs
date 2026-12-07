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

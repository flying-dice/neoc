//! Loading native modules: a shared library that exports `luaopen_<name>` (an mlua `#[lua_module]`) and
//! `neoc_module_abi` (`neoc_module::abi!()`).
//!
//! This is the only place neoc opens a library. It implements [`NativeLoader`], which `require` (through an alias or a
//! path) and `package.loadlib` of `neoc-vm-core` open libraries with; an embedder that forbids native code never
//! constructs a [`DynamicLoader`]. Which file a `require` reaches, and the `luaopen_` naming, are the core's.
//!
//! The library calls the Luau C API through symbols the host exports (`neoc`'s build script), and shares mlua's data
//! layout with the host: that is what the ABI string says, and why a library built for another neoc is refused.

// opening a library and calling into it is unsafe by nature; this crate is where that is done, and only here
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char};
use std::path::Path;

use libloading::Library;
use mlua::{Function, Lua, ffi};
use neoc_vm_core::resolve::{NativeLoader, luaopen_symbol};
use object::Object;

/// Opens libraries from the file system. A library stays loaded until the process ends: a module's functions live in
/// it, and a script may keep them.
#[derive(Default)]
pub struct DynamicLoader;

impl DynamicLoader {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

/// Leaves `library` loaded until the process ends, whatever becomes of its loader: dropping it would unload it, and a
/// worker thread may still have the module's thread-exit destructors to run.
fn keep(library: Library) {
    std::mem::forget(library);
}

/// The refusal of a library that exports no `neoc_module_abi`.
fn not_a_module(name: &str, path: &str) -> String {
    format!(
        "native module {name} ({path}) is not a neoc module: it has no `{}`. Build it with the neoc-module crate; \
         this neoc expects {}",
        neoc_abi::SYMBOL,
        neoc_abi::ABI
    )
}

/// The ABI string `library` was built with.
fn abi_of(library: &Library, name: &str, path: &str) -> Result<String, String> {
    // SAFETY: the symbol is `extern "C" fn() -> *const c_char` by the contract in `neoc-abi`
    let symbol =
        unsafe { library.get::<unsafe extern "C" fn() -> *const c_char>(neoc_abi::SYMBOL.as_bytes()) }
            .map_err(|_| not_a_module(name, path))?;
    // SAFETY: it returns a NUL-terminated string that lives as long as the library
    let text = unsafe { CStr::from_ptr(symbol()) };
    Ok(text.to_string_lossy().into_owned())
}

/// The `mlua` version in an ABI string (`neoc-module/1 luau/0.700 mlua/0.11.4`).
fn mlua_version(abi: &str) -> Option<&str> {
    abi.split_whitespace().find_map(|part| part.strip_prefix("mlua/"))
}

/// The refusal of a library built for `built_with` by a neoc that is `expected`: both strings, and how to fix it.
fn mismatch(name: &str, path: &str, built_with: &str, expected: &str) -> String {
    let pin = mlua_version(expected)
        .map_or_else(String::new, |version| format!(" and pin `mlua = \"={version}\"` in its Cargo.toml"));
    format!(
        "native module {name} ({path}) was built for `{built_with}`, but this neoc is `{expected}`. \
         Rebuild it against the neoc-module crate that matches this neoc{pin}"
    )
}

/// The ABI string a library file carries, found as the text `neoc-module/<n> luau/<release> mlua/<version>` among its
/// bytes: `neoc_module::abi!()` puts it there as a literal. `None` when there is none.
fn abi_text(bytes: &[u8]) -> Option<String> {
    const PREFIX: &[u8] = b"neoc-module/";
    let mut found = None;
    let mut from = 0;
    while let Some(at) = bytes[from..].windows(PREFIX.len()).position(|window| window == PREFIX) {
        let start = from + at;
        let end = bytes[start..]
            .iter()
            .position(|byte| !(0x20..0x7f).contains(byte))
            .map_or(bytes.len(), |n| start + n);
        from = start + PREFIX.len();
        let Ok(text) = std::str::from_utf8(&bytes[start..end]) else { continue };
        let parts: Vec<&str> = text.split(' ').collect();
        if let [interface, luau, mlua] = parts[..]
            && interface.len() > PREFIX.len()
            && luau.starts_with("luau/")
            && mlua.starts_with("mlua/")
        {
            // the one this neoc expects wins over any other string of the shape (a dependency's own)
            if text == neoc_abi::ABI {
                return Some(text.to_owned());
            }
            found.get_or_insert_with(|| text.to_owned());
        }
    }
    found
}

/// The names an object file exports, without the `_` Mach-O puts before a C name.
fn exported_names(object: &object::File<'_>) -> Vec<String> {
    let Ok(exports) = object.exports() else { return Vec::new() };
    exports
        .filter_map(|export| {
            let export = export.ok()?;
            let name = export.name();
            let name = std::str::from_utf8(name.name()?).ok()?;
            Some(name.strip_prefix('_').unwrap_or(name).to_owned())
        })
        .collect()
}

/// The ABI string of a library whose exports are `exports` and whose bytes are `bytes`, refused when it is not a neoc
/// module or was built for another neoc.
fn abi_of_file(bytes: &[u8], exports: &[String], name: &str, path: &str) -> Result<String, String> {
    if !exports.iter().any(|export| export == neoc_abi::SYMBOL) {
        return Err(not_a_module(name, path));
    }
    match abi_text(bytes) {
        Some(built_with) if built_with == neoc_abi::ABI => Ok(built_with),
        Some(built_with) => Err(mismatch(name, path, &built_with, neoc_abi::ABI)),
        None => Err(format!(
            "native module {name} ({path}) exports `{}` but carries no ABI string to read",
            neoc_abi::SYMBOL
        )),
    }
}

/// Refuses a library that is not a neoc module, or was built for another neoc, by reading its file: opening a shared
/// library runs its load-time initialisers, so nothing that fails this is ever opened. A file this cannot read as an
/// object file (it is not a library at all) is left to the system's opening, which says why it cannot be opened.
fn read_before_opening(file: &Path, name: &str, path: &str) -> Result<(), String> {
    let bytes =
        std::fs::read(file).map_err(|e| format!("native module {name} ({path}) cannot be opened: {e}"))?;
    let Ok(object) = object::File::parse(bytes.as_slice()) else { return Ok(()) };
    abi_of_file(&bytes, &exported_names(&object), name, path).map(|_| ())
}

/// Whether the library at `path` is the native module `name` built for this neoc, read from its file alone: it is a
/// shared library, exports `neoc_module_abi` and `luaopen_<name>`, and carries this neoc's ABI string. Nothing in it
/// runs, not even its load-time initialisers. Returns the ABI string, which is then [`neoc_abi::ABI`].
///
/// # Errors
/// What is wrong with the library, in a sentence that names it.
pub fn inspect(path: &str, name: &str) -> Result<String, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("native module {name} ({path}) cannot be read: {e}"))?;
    inspect_bytes(&bytes, name, path)
}

/// [`inspect`] of a library's `bytes`, already read (from `path`, which names it in a refusal): what `neoc compile`
/// checks of the exact bytes it carries, without opening them.
///
/// # Errors
/// What is wrong with the library, in a sentence that names it.
pub fn inspect_bytes(bytes: &[u8], name: &str, path: &str) -> Result<String, String> {
    let object = object::File::parse(bytes)
        .map_err(|e| format!("native module {name} ({path}) is not a shared library: {e}"))?;
    let exports = exported_names(&object);
    let abi = abi_of_file(bytes, &exports, name, path)?;
    let entry = luaopen_symbol(name);
    if !exports.contains(&entry) {
        return Err(format!("native module {name} ({path}) has no `{entry}`: is it the module {name}?"));
    }
    Ok(abi)
}

/// Opens the library at `path` as the module `name` and checks that it was built for this neoc: what [`DynamicLoader`]
/// does before it calls the library, and what an operator's startup check does to every library it finds.
fn open(path: &str, name: &str) -> Result<Library, String> {
    // an absolute path: a bare file name would be searched for on the system's library path
    let file = std::path::absolute(path).map_err(|e| format!("native module {name} ({path}): {e}"))?;
    read_before_opening(&file, name, path)?;
    // SAFETY: loading a library runs its initialisers; the file says it is a neoc module for this neoc, and the
    // person allowed it to load
    let library = unsafe { Library::new(&file) }
        .map_err(|e| format!("native module {name} ({path}) cannot be opened: {e}"))?;
    let built_with = abi_of(&library, name, path)?;
    if built_with != neoc_abi::ABI {
        return Err(mismatch(name, path, &built_with, neoc_abi::ABI));
    }
    Ok(library)
}

/// Whether the library at `path` can be loaded as the module `name` by this neoc: it opens, was built for this ABI and
/// exports its `luaopen_` function.
///
/// # Errors
/// What is wrong with the library, in a sentence that names it.
pub fn check(path: &str, name: &str) -> Result<(), String> {
    let library = open(path, name)?;
    let symbol = luaopen_symbol(name);
    // SAFETY: only the symbol's presence is checked; it is not called
    unsafe { library.get::<ffi::lua_CFunction>(symbol.as_bytes()) }
        .map(|_| ())
        .map_err(|_| format!("native module {name} ({path}) has no `{symbol}`"))
}

impl NativeLoader for DynamicLoader {
    fn exists(&self, path: &str) -> bool {
        Path::new(path).is_file()
    }

    fn open(&self, lua: &Lua, path: &str, symbol: &str) -> mlua::Result<Option<Function>> {
        let module = symbol.strip_prefix("luaopen_").unwrap_or(symbol);
        let library =
            open(path, module).map_err(|detail| mlua::Error::external(format!("require: {detail}")))?;
        // SAFETY: `luaopen_*` is `int (lua_State*)`, which is what mlua's `#[lua_module]` generates
        let Ok(entry) = (unsafe { library.get::<ffi::lua_CFunction>(symbol.as_bytes()) }) else {
            return Ok(None);
        };
        let entry = *entry;
        // SAFETY: the function is the module's entry point, compatible by the ABI check
        let function = unsafe { lua.create_c_function(entry) }?;
        keep(library);
        Ok(Some(function))
    }

    fn link(&self, path: &str) -> mlua::Result<()> {
        let library =
            open(path, "library").map_err(|detail| mlua::Error::external(format!("require: {detail}")))?;
        keep(library);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mismatch_names_both_builds_the_mlua_to_pin_and_the_fix() {
        let message = mismatch(
            "my_lib",
            "./my_lib.so",
            "neoc-module/1 luau/0.600 mlua/0.10.0",
            "neoc-module/1 luau/0.700 mlua/0.11.4",
        );
        for expected in [
            "my_lib (./my_lib.so)",
            "`neoc-module/1 luau/0.600 mlua/0.10.0`",
            "this neoc is `neoc-module/1 luau/0.700 mlua/0.11.4`",
            "Rebuild it against the neoc-module crate",
            "mlua = \"=0.11.4\"",
        ] {
            assert!(message.contains(expected), "{expected} in {message}");
        }
    }

    #[test]
    fn the_abi_string_is_found_among_a_files_bytes_and_other_text_is_not_mistaken_for_it() {
        let ours = format!("junk\0crates/neoc-module/src/lib.rs\0{}\0more", neoc_abi::ABI);
        assert_eq!(abi_text(ours.as_bytes()).as_deref(), Some(neoc_abi::ABI));
        let stale = b"x\0neoc-module/1 luau/1 mlua/0.0.0\0y";
        assert_eq!(abi_text(stale).as_deref(), Some("neoc-module/1 luau/1 mlua/0.0.0"));
        assert_eq!(abi_text(b"neoc-module/ only a path neoc-module/src"), None);
    }

    #[test]
    fn a_file_that_exports_no_abi_is_refused_before_it_is_opened() {
        // this test's own executable is an object file with no `neoc_module_abi`, and could not be opened as a library
        let exe = std::env::current_exe().unwrap();
        let error = check(&exe.to_string_lossy(), "x").unwrap_err();
        assert!(error.contains("is not a neoc module"), "{error}");
    }

    #[test]
    fn inspecting_a_file_that_is_not_a_module_says_so_without_opening_it() {
        let exe = std::env::current_exe().unwrap();
        let error = inspect(&exe.to_string_lossy(), "x").unwrap_err();
        assert!(error.contains("is not a neoc module"), "{error}");
        let dir = std::env::temp_dir().join(format!("neoc-native-inspect-{}", std::process::id()));
        std::fs::write(&dir, b"not a library").unwrap();
        let error = inspect(&dir.to_string_lossy(), "x").unwrap_err();
        std::fs::remove_file(&dir).unwrap();
        assert!(error.contains("is not a shared library"), "{error}");
        let error = inspect("/nonexistent/libx.so", "x").unwrap_err();
        assert!(error.contains("cannot be read"), "{error}");
    }

    #[test]
    fn the_running_neocs_abi_string_carries_an_mlua_version() {
        assert!(mlua_version(neoc_abi::ABI).is_some(), "{}", neoc_abi::ABI);
        assert_eq!(mlua_version("neoc-module/1 luau/0.1"), None);
    }
}

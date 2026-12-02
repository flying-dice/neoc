//! Loading native modules: a shared library that exports `luaopen_<name>` (an mlua `#[lua_module]`) and
//! `neoc_module_abi` (`neoc_module::abi!()`).
//!
//! This is the only place neoc opens a library. It implements [`NativeLoader`], which the C loaders and
//! `package.loadlib` of `neoc-vm-core` open libraries with; an embedder that forbids native code never constructs a
//! [`DynamicLoader`]. Where the names of the files come from (`package.cpath`), and the `luaopen_` naming, are the core's.
//!
//! The library calls the Luau C API through symbols the host exports (`neoc`'s build script), and shares mlua's data
//! layout with the host: that is what the ABI string says, and why a library built for another neoc is refused.

// opening a library and calling into it is unsafe by nature; this crate is where that is done, and only here
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use libloading::Library;
use mlua::{Function, Lua, ffi};
use neoc_vm_core::resolve::{NativeLoader, luaopen_symbol};

/// Opens libraries from the file system. A library stays loaded until the process ends: a module's functions live in
/// it, and a script may keep them.
#[derive(Default)]
pub struct DynamicLoader {
    open: Mutex<Vec<Library>>,
}

impl DynamicLoader {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn keep(&self, library: Library) {
        self.open.lock().unwrap_or_else(PoisonError::into_inner).push(library);
    }
}

/// The ABI string `library` was built with.
fn abi_of(library: &Library, name: &str, path: &str) -> Result<String, String> {
    // SAFETY: the symbol is `extern "C" fn() -> *const c_char` by the contract in `neoc-abi`
    let symbol = unsafe { library.get::<unsafe extern "C" fn() -> *const c_char>(neoc_abi::SYMBOL.as_bytes()) }
        .map_err(|_| {
            format!(
                "native module {name} ({path}) is not a neoc module: it has no `{}`. Build it with the neoc-module crate; \
                 this neoc expects {}",
                neoc_abi::SYMBOL,
                neoc_abi::ABI
            )
        })?;
    // SAFETY: it returns a NUL-terminated string that lives as long as the library
    let text = unsafe { CStr::from_ptr(symbol()) };
    Ok(text.to_string_lossy().into_owned())
}

/// Opens the library at `path` as the module `name` and checks that it was built for this neoc: what [`DynamicLoader`]
/// does before it calls the library, and what an operator's startup check does to every library it finds.
fn open(path: &str, name: &str) -> Result<Library, String> {
    // an absolute path: a bare file name would be searched for on the system's library path
    let file = std::path::absolute(path).map_err(|e| format!("native module {name} ({path}): {e}"))?;
    // SAFETY: loading a library runs its initialisers; the person allowed this module to load
    let library = unsafe { Library::new(&file) }.map_err(|e| format!("native module {name} ({path}) cannot be opened: {e}"))?;
    let built_with = abi_of(&library, name, path)?;
    if built_with != neoc_abi::ABI {
        return Err(format!(
            "native module {name} ({path}) was built for `{built_with}`, but this neoc is `{}`. \
             Rebuild it against the neoc-module crate that matches this neoc",
            neoc_abi::ABI
        ));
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
        let library = open(path, module).map_err(|detail| mlua::Error::external(format!("require: {detail}")))?;
        // SAFETY: `luaopen_*` is `int (lua_State*)`, which is what mlua's `#[lua_module]` generates
        let Ok(entry) = (unsafe { library.get::<ffi::lua_CFunction>(symbol.as_bytes()) }) else {
            return Ok(None);
        };
        let entry = *entry;
        // SAFETY: the function is the module's entry point, compatible by the ABI check
        let function = unsafe { lua.create_c_function(entry) }?;
        self.keep(library);
        Ok(Some(function))
    }

    fn link(&self, path: &str) -> mlua::Result<()> {
        let library = open(path, "library").map_err(|detail| mlua::Error::external(format!("require: {detail}")))?;
        self.keep(library);
        Ok(())
    }
}

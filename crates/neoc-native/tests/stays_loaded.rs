//! A library a [`DynamicLoader`] opened stays loaded after the loader is gone (story 010, criterion 16): a worker thread
//! may still have the module's thread-exit destructors to run while neoc shuts down.
//!
//! The library built here holds a mark in its own memory. The system keeps that memory for as long as the library is
//! loaded, and a library opened afresh starts with no mark, so a mark that is still there says it was never unloaded.

// native modules load on Linux and macOS only (decision 009)
#![cfg(unix)]
// opening a library and calling into it is unsafe by nature
#![allow(unsafe_code)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

use libloading::Library;
use mlua::Lua;
use neoc_native::DynamicLoader;
use neoc_vm_core::resolve::{NativeLoader, luaopen_symbol};

/// Builds the native module `name`, which exports `set_mark` and `mark`.
fn build_module(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let source = dir.join(format!("{name}.rs"));
    let library = dir.join(format!("{name}{}", std::env::consts::DLL_SUFFIX));
    let code = format!(
        r#"use std::sync::atomic::{{AtomicU32, Ordering}};
static MARK: AtomicU32 = AtomicU32::new(0);
#[no_mangle] pub extern "C" fn {abi_symbol}() -> *const u8 {{ "{abi}\0".as_ptr() }}
#[no_mangle] pub extern "C" fn {entry}(_: *mut u8) -> i32 {{ 0 }}
#[no_mangle] pub extern "C" fn set_mark() {{ MARK.store(1, Ordering::SeqCst) }}
#[no_mangle] pub extern "C" fn mark() -> u32 {{ MARK.load(Ordering::SeqCst) }}
"#,
        abi_symbol = neoc_abi::SYMBOL,
        abi = neoc_abi::ABI,
        entry = luaopen_symbol(name),
    );
    std::fs::write(&source, code).unwrap();
    let built = Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into()))
        .args(["--crate-type", "cdylib", "-o"])
        .args([&library, &source])
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    library
}

/// Sets the library's mark, through a handle of its own that is closed again.
fn set_mark(path: &Path) {
    // SAFETY: the library is `build_module`'s, whose `set_mark` takes and returns nothing
    unsafe { Library::new(path).unwrap().get::<unsafe extern "C" fn()>(b"set_mark").unwrap()() }
}

/// Whether the library still holds the mark `set_mark` left.
fn is_marked(path: &Path) -> bool {
    // SAFETY: the library is `build_module`'s, whose `mark` takes nothing and returns a `u32`
    unsafe { Library::new(path).unwrap().get::<unsafe extern "C" fn() -> u32>(b"mark").unwrap()() == 1 }
}

#[test]
fn a_library_opened_for_its_entry_stays_loaded_when_the_loader_and_its_engine_are_dropped() {
    let library = build_module("kept_open");
    let lua = Lua::new();
    let loader: Box<dyn NativeLoader> = Box::new(DynamicLoader::new());
    let entry = loader.open(&lua, library.to_str().unwrap(), &luaopen_symbol("kept_open")).unwrap();
    entry.expect("the module has its entry").call::<()>(()).unwrap();
    set_mark(&library);

    drop(lua);
    drop(loader);

    assert!(is_marked(&library), "the library was unloaded with the loader");
}

#[test]
fn a_library_that_is_only_linked_stays_loaded_when_the_loader_is_dropped() {
    let library = build_module("kept_link");
    let loader: Box<dyn NativeLoader> = Box::new(DynamicLoader::new());
    loader.link(library.to_str().unwrap()).unwrap();
    set_mark(&library);

    drop(loader);

    assert!(is_marked(&library), "the library was unloaded with the loader");
}

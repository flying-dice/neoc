//! Story 010, criterion 16: a library stays loaded until the process ends, even once its loader is gone. Unloading one at
//! shutdown crashes only now and then (a worker thread must still have the library's code to run), so these ask the
//! system whether the library is loaded, which has one answer every time.
#![cfg(unix)]
// asking the system about a library is unsafe by nature
#![allow(unsafe_code)]
// clippy's allow-*-in-tests covers #[test] functions only; a failed step of a helper should fail the test too
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

use libloading::os::unix::Library;
use mlua::Lua;
use neoc_native::DynamicLoader;
use neoc_vm_core::resolve::NativeLoader;

/// Builds the smallest library the loader accepts, `kept.<ext>` in `dir`: its entry is there to be found, never called.
fn build_library(dir: &Path) -> PathBuf {
    let source = dir.join("kept.rs");
    let code = format!(
        r#"
        #[unsafe(no_mangle)]
        pub extern "C" fn neoc_module_abi() -> *const std::ffi::c_char {{ c"{}".as_ptr() }}
        #[unsafe(no_mangle)]
        pub extern "C" fn luaopen_kept(_: *mut std::ffi::c_void) -> std::ffi::c_int {{ 0 }}
        "#,
        neoc_abi::ABI
    );
    std::fs::write(&source, code).unwrap();
    let library = dir.join(format!("kept{}", std::env::consts::DLL_SUFFIX));
    let built = Command::new("rustc")
        .args(["--edition", "2024", "--crate-type", "cdylib", "-o"])
        .args([&library, &source])
        .status()
        .unwrap();
    assert!(built.success(), "building the library");
    library
}

/// Whether the library at `path` is loaded in this process. It is not loaded by asking.
fn is_loaded(path: &Path) -> bool {
    // SAFETY: with `RTLD_NOLOAD` nothing is loaded, so no initialiser runs
    unsafe { Library::open(Some(path), libc::RTLD_NOLOAD | libc::RTLD_LAZY) }.is_ok()
}

#[test]
fn a_library_opened_for_its_entry_outlives_the_loader() {
    let dir = tempfile::tempdir().unwrap();
    let library = build_library(dir.path());
    assert!(!is_loaded(&library), "loaded before it is opened");
    {
        let (lua, loader) = (Lua::new(), DynamicLoader::new());
        let entry = loader.open(&lua, library.to_str().unwrap(), "luaopen_kept").unwrap();
        assert!(entry.is_some(), "the library has its entry");
    }
    assert!(is_loaded(&library), "unloaded with its loader");
}

#[test]
fn a_library_only_linked_outlives_the_loader() {
    let dir = tempfile::tempdir().unwrap();
    let library = build_library(dir.path());
    assert!(!is_loaded(&library), "loaded before it is linked");
    {
        let loader = DynamicLoader::new();
        loader.link(library.to_str().unwrap()).unwrap();
    }
    assert!(is_loaded(&library), "unloaded with its loader");
}

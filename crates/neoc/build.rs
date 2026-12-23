//! A native module leaves the Luau C API undefined and is bound to the `neoc` that loads it, so the binary exports
//! the symbols of the Luau it carries (`lua_*`, `luaL_*`) from its dynamic symbol table.
//!
//! On Linux it exports those and nothing else (`luau.exports`). A library's own symbols are looked up in the program
//! first, so with every symbol exported, a module that links Rust's standard library as a shared library would run half
//! of it from there and half from neoc, each with its own state.

/// The commit this neoc is built from, for the dependency lines of the projects `neoc init` writes when the checkout
/// is not there to point at: `NEOC_GIT_REV` when the build is told it (a container is built without `.git`), else the
/// checkout's `HEAD`. Empty when neither is there.
fn git_rev() -> String {
    std::env::var("NEOC_GIT_REV")
        .ok()
        .filter(|rev| !rev.is_empty())
        .or_else(|| {
            std::process::Command::new("git")
                .args(["rev-parse", "HEAD"])
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        })
        .unwrap_or_default()
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../.git/logs/HEAD");
    println!("cargo:rerun-if-env-changed=NEOC_GIT_REV");
    println!("cargo:rustc-env=NEOC_GIT_REV={}", git_rev());
    // the release tag this neoc is built for (`v1.2.3`), set by the release workflow: `neoc init` pins a native
    // module's `neoc-module` to it, so the module is built against the same release as the neoc that tests it
    println!("cargo:rerun-if-env-changed=NEOC_RELEASE_TAG");
    println!(
        "cargo:rustc-env=NEOC_RELEASE_TAG={}",
        std::env::var("NEOC_RELEASE_TAG").unwrap_or_default()
    );
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => println!("cargo:rustc-link-arg-bins=-Wl,-export_dynamic"),
        Ok("linux") => {
            println!("cargo:rerun-if-changed=luau.exports");
            println!(
                "cargo:rustc-link-arg-bins=-Wl,--dynamic-list={}/luau.exports",
                std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()
            );
        }
        _ => {}
    }
}

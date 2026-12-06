//! Builds the console (Svelte + Vite, in `console/`) so `cargo build` produces one binary with it embedded.
//!
//! - With `bun` on PATH the console is (re)built whenever its sources change.
//! - Without it (or with `NEOCLOUD_SKIP_CONSOLE_BUILD=1`) an existing `console/dist` is embedded as it is; when there
//!   is none, a placeholder page says how to build it, so the Rust build never fails for want of a JS toolchain.

use std::{path::Path, process::Command};

fn main() -> std::io::Result<()> {
    for path in [
        "console/src",
        "console/index.html",
        "console/package.json",
        "console/bun.lock",
        "console/vite.config.ts",
        "console/svelte.config.js",
        "console/tsconfig.json",
        "console/tsconfig.app.json",
        "console/public",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=NEOCLOUD_SKIP_CONSOLE_BUILD");
    // a native module leaves the Luau C API undefined and is bound to the binary that loads it (a library the
    // operator installs where the node's `LUA_CPATH` names), so the binary exports the symbols of the Luau it carries, as `neoc` does
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => println!("cargo:rustc-link-arg-bins=-Wl,-export_dynamic"),
        Ok("linux") => println!("cargo:rustc-link-arg-bins=-Wl,--export-dynamic"),
        _ => {}
    }
    let console = Path::new("console");
    let dist = console.join("dist");
    let skip = std::env::var("NEOCLOUD_SKIP_CONSOLE_BUILD").is_ok_and(|v| v == "1");
    if !skip && bun_available() {
        // every time, not only when node_modules is missing: a dependency bump must not build against stale packages
        // (a no-op in well under a second when they are current)
        run(Command::new("bun").args(["install", "--frozen-lockfile"]).current_dir(console));
        if !run(Command::new("bun").args(["run", "build"]).current_dir(console)) {
            println!("cargo:warning=the console build failed; embedding whatever console/dist holds");
        }
    }
    if !dist.join("index.html").exists() {
        std::fs::create_dir_all(&dist)?;
        std::fs::write(
            dist.join("index.html"),
            "<!doctype html><meta charset=utf-8><title>NeoCloud</title><body style=\"font:16px system-ui;padding:3rem\">\
             <h1>NeoCloud</h1><p>This binary was built without its console. Install <a href=\"https://bun.sh\">Bun</a> \
             and rebuild, or run <code>bun run build</code> in <code>crates/neocloud/console</code> first.</p>",
        )?;
        println!(
            "cargo:warning=no console build found: embedding a placeholder page (install bun to build it)"
        );
    }
    Ok(())
}

fn bun_available() -> bool {
    Command::new("bun").arg("--version").output().is_ok_and(|o| o.status.success())
}

fn run(command: &mut Command) -> bool {
    match command.status() {
        Ok(status) => status.success(),
        Err(error) => {
            println!("cargo:warning=could not run {command:?}: {error}");
            false
        }
    }
}

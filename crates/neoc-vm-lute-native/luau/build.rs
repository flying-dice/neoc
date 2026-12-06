//! Compiles the C++ half of `@lute/luau` (cpp/: Lute's parser bridge and module resolver) against the Luau headers kept
//! in luau/, which are those of the Luau that `mlua-sys` builds and links (`luau0-src`). The objects call into that
//! Luau (its parser, compiler, require navigator and VM) and are linked with it into the one program.
//!
//! The headers describe the layout of Luau's C++ classes, so they must be the ones of the Luau that is linked: the
//! build refuses to go on when the workspace's `Cargo.lock` locks another `luau0-src` than [`LUAU0_SRC`], the one the
//! headers were copied from. Updating mlua means copying the headers of its `luau0-src` here and updating the constant.

use std::error::Error;
use std::fs;
use std::path::Path;

/// The `luau0-src` release luau/ was copied from (its `luau/<component>/include` folders).
const LUAU0_SRC: &str = "0.22.0+luau740";

/// The C++ sources, in cpp/.
const SOURCES: &[&str] = &["luau.cpp", "resolvemodule.cpp", "filevfs.cpp", "modulepath.cpp", "fileutils.cpp"];

/// The Luau components whose headers the sources include, in luau/.
const COMPONENTS: &[&str] = &["Common", "Ast", "Compiler", "Config", "Require", "VM"];

fn main() -> Result<(), Box<dyn Error>> {
    let manifest = std::env::var("CARGO_MANIFEST_DIR")?;
    let manifest = Path::new(&manifest);

    check_luau_version(&manifest.join("../../../Cargo.lock"))?;

    let mut build = cc::Build::new();
    build.cpp(true).std("c++17").warnings(false);
    // the defines `luau0-src` builds Luau with, so the headers read the same here as there
    build
        .define("LUAI_MAXCSTACK", "1000000")
        .define("LUA_VECTOR_SIZE", "3")
        .define("LUA_API", "extern \"C\"")
        // Lute's assertions are off in its release builds; here too, in every profile
        .define("NDEBUG", None);
    for component in COMPONENTS {
        build.include(manifest.join("luau").join(component).join("include"));
    }
    for source in SOURCES {
        let path = manifest.join("cpp").join(source);
        println!("cargo:rerun-if-changed={}", path.display());
        build.file(path);
    }
    println!("cargo:rerun-if-changed={}", manifest.join("cpp").display());
    println!("cargo:rerun-if-changed={}", manifest.join("luau").display());
    build.try_compile("neoc_lute_luau")?;
    Ok(())
}

/// Refuses a `Cargo.lock` that locks a `luau0-src` other than [`LUAU0_SRC`]: the headers in luau/ would not describe
/// the Luau that is linked.
fn check_luau_version(lock: &Path) -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={}", lock.display());
    let text =
        fs::read_to_string(lock).map_err(|error| format!("cannot read {}: {error}", lock.display()))?;
    let versions: Vec<&str> = text
        .split("[[package]]")
        .filter(|package| package.lines().any(|line| line.trim() == "name = \"luau0-src\""))
        .filter_map(|package| {
            package.lines().find_map(|line| line.trim().strip_prefix("version = \"")?.strip_suffix('"'))
        })
        .collect();
    if versions != [LUAU0_SRC] {
        return Err(format!(
            "@lute/luau's C++ is compiled against the headers of luau0-src {LUAU0_SRC}, but Cargo.lock locks {versions:?}: \
             copy the new release's luau/<component>/include folders into crates/neoc-vm-lute-native/luau/luau and \
             update LUAU0_SRC in its build.rs"
        )
        .into());
    }
    Ok(())
}

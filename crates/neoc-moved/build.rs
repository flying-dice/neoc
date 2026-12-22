//! Compiles cpp/closure.cpp against the internal headers of Luau's VM kept in luau/, which are those of the `luau0-src`
//! that mlua links. `neoc-vm-lute-luau`, whose public headers this uses too, refuses to build with another release.

fn main() {
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let public = dir.join("../neoc-vm-lute-native/luau/luau");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .warnings(false)
        // as `luau0-src` builds Luau, so that the headers read the same here as there
        .define("LUAI_MAXCSTACK", "1000000")
        .define("LUA_VECTOR_SIZE", "3")
        .define("LUA_API", "extern \"C\"")
        .define("NDEBUG", None)
        .include(dir.join("luau"))
        .include(public.join("VM/include"))
        .include(public.join("Common/include"))
        .file(dir.join("cpp/closure.cpp"))
        .compile("neoc_moved");
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rerun-if-changed=luau");
}

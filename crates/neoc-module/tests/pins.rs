//! neoc-module pins mlua and mlua-ir itself (a module depends on it alone, and the workspace's mlua-ir carries `send`,
//! which mlua's module mode refuses): the pins must be the workspace's, or a module would build with another mlua-ir
//! than neoc's, or another mlua than the ABI names.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

fn manifest(path: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

/// The folders that a manifest takes mlua-ir from, seen from the workspace's root.
fn mlua_ir_paths(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with("mlua-ir"))
        .filter_map(|line| line.split("path = \"").nth(1)?.split('"').next())
        .map(|path| path.trim_start_matches("../").to_owned())
        .collect()
}

#[test]
fn mlua_ir_is_the_workspaces_copy() {
    let workspace = mlua_ir_paths(&manifest("../../Cargo.toml"));
    assert_eq!(workspace.len(), 2, "mlua-ir and mlua-ir-gen");
    assert_eq!(
        mlua_ir_paths(&manifest("Cargo.toml")),
        workspace,
        "a module is built with the workspace's mlua-ir"
    );
}

#[test]
fn mlua_is_the_abis_version() {
    let workspace = manifest("../../Cargo.toml");
    let pin = format!("mlua        = {{ version = \"={}\"", neoc_abi::MLUA);
    assert!(workspace.contains(&pin), "the workspace must pin {pin} ...}}: the mlua the ABI names");
    assert!(
        manifest("Cargo.toml").contains("mlua = { workspace = true }"),
        "neoc-module takes the workspace's mlua pin"
    );
}

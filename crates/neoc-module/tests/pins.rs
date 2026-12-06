//! neoc-module pins mlua and mlua-ir itself (a module depends on it alone, and the workspace's mlua-ir carries `send`,
//! which mlua's module mode refuses): the pins must be the workspace's, or a module would build with another mlua-ir
//! than neoc's, or another mlua than the ABI names.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

fn manifest(path: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

/// The `rev = "..."` of every line that pins the mlua-ir repository.
fn mlua_ir_revs(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.contains("github.com/flying-dice/mlua-ir"))
        .map(|line| {
            line.split("rev = \"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or("").to_owned()
        })
        .collect()
}

#[test]
fn mlua_ir_is_the_workspaces_revision() {
    let workspace = mlua_ir_revs(&manifest("../../Cargo.toml"));
    let ours = mlua_ir_revs(&manifest("Cargo.toml"));
    assert!(!workspace.is_empty() && !ours.is_empty());
    for rev in ours {
        assert!(
            workspace.iter().all(|w| *w == rev),
            "neoc-module pins mlua-ir {rev}, the workspace {workspace:?}"
        );
    }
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

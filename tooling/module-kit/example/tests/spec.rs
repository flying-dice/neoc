//! The example's spec, without a test framework: what the kit hands every module's spec.
//!
//! - `NEOC`: the kit's neoc.
//! - `SPEC_LIBRARY`: the built library, `neoc-kit_example.so`; its folder goes on LUA_CPATH.
//! - `SPEC_BENCH_REPORT`: the kit's bench.json, when the kit benched first.

use std::path::PathBuf;
use std::process::{Command, Output};

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set: run it with the neoc module kit (neoc-kit spec)"))
}

fn main() {
    let neoc = var("NEOC");
    let library = PathBuf::from(var("SPEC_LIBRARY"));
    let ext = library.extension().expect("SPEC_LIBRARY has an extension").to_string_lossy().into_owned();
    let cpath = format!("{}/neoc-?.{ext}", library.parent().expect("SPEC_LIBRARY has a folder").display());
    let run = |allow: bool| -> Output {
        let mut command = Command::new(&neoc);
        command.args(["run", "--no-prompt"]);
        if allow {
            command.args(["--allow", "kit_example"]);
        }
        command.args(["-e", "print(require('kit_example').encode_ints({1, 2, 3}))"]);
        command.env("LUA_CPATH", &cpath).output().expect("NEOC runs")
    };

    let granted = run(true);
    assert!(granted.status.success(), "{}", String::from_utf8_lossy(&granted.stderr));
    assert_eq!(String::from_utf8_lossy(&granted.stdout).trim(), "[1,2,3]");
    println!("ok: an installed and granted module loads and encodes");

    let refused = run(false);
    assert!(!refused.status.success(), "kit_example loaded without --allow kit_example");
    println!("ok: a module that is not granted is refused");

    if let Ok(report) = std::env::var("SPEC_BENCH_REPORT") {
        let report = std::fs::read_to_string(&report).unwrap_or_else(|e| panic!("{report}: {e}"));
        assert!(report.contains("\"encode_ints\""), "bench.json has no encode_ints");
        println!("ok: the bench report has encode_ints");
    }
}

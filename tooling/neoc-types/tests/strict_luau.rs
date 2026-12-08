#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // integration-test helpers
//! Every `crates/neoc-vm/tests/scripts/<module>.luau` is written in Luau's strict mode and type-checks against the type definitions
//! this crate generates (`tooling/neoc-types/types`, one file per module, which `neoc_types` keeps current): what a
//! script may write is what the definitions say, so a definition that goes wrong (or a script that stops being
//! careful) fails here. So does `crates/neoc/tests/fixtures/syntax.luau`, the typed script `crates/neoc/tests/cli.rs`
//! runs with `neoc run`. A script reaches `require("@neoc/fs")`'s file through the `.luaurc` beside it, as a
//! project reaches it through the one `neoc init` writes.
//!
//! luau-lsp does the checking. It is looked for on `PATH`, then at `~/.local/bin/luau-lsp`, as
//! `crates/neoc/tests/init.rs` does. Where it is not installed the test says it was skipped and passes,
//! so `cargo test` needs nothing installed; with `NEOC_REQUIRE_LUAU_LSP` set a missing luau-lsp is a failure (a
//! skipped check is not a pass).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The first line of every script.
const STRICT: &str = "--!strict";

fn scripts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/neoc-vm/tests/scripts")
}

/// The typed script the `neoc` CLI's tests run.
fn syntax_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/neoc/tests/fixtures/syntax.luau")
}

/// Every script: the module scripts, sorted, and the syntax fixture.
fn scripts() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(scripts_dir())
        .expect("the scripts directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "luau"))
        .collect();
    found.sort();
    assert!(!found.is_empty(), "no tests/scripts/*.luau was found");
    found.push(syntax_fixture());
    found
}

/// The program `name` in `folder`: on Windows a program's file has an ending (`luau-lsp.exe`).
fn program_in(folder: &Path, name: &str) -> Option<PathBuf> {
    let endings: &[&str] = if cfg!(windows) { &["", ".exe", ".cmd", ".bat"] } else { &[""] };
    endings.iter().map(|ending| folder.join(format!("{name}{ending}"))).find(|candidate| candidate.is_file())
}

/// luau-lsp: the first on `PATH`, else `~/.local/bin/luau-lsp`.
fn luau_lsp() -> Option<PathBuf> {
    let on_path = std::env::var_os("PATH")
        .and_then(|path| std::env::split_paths(&path).find_map(|folder| program_in(&folder, "luau-lsp")));
    on_path.or_else(|| {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
        program_in(&Path::new(&home).join(".local").join("bin"), "luau-lsp")
    })
}

/// The scripts whose first line is not `--!strict`.
fn not_strict(scripts: &[PathBuf]) -> Vec<String> {
    scripts
        .iter()
        .filter(|script| {
            let text = std::fs::read_to_string(script).expect("a script");
            // a checkout on Windows may end its lines with `\r\n`
            text.lines().next().map(str::trim_end) != Some(STRICT)
        })
        .map(|script| script.display().to_string())
        .collect()
}

/// The type and syntax errors in luau-lsp's plain output (`path:line:col: (W0) TypeError: message`, a message
/// continuing on the lines after), each with its continuation lines.
fn errors(output: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut in_error = false;
    for line in output.lines() {
        let starts_finding = line.contains(": (") && !line.starts_with(char::is_whitespace);
        if starts_finding {
            in_error = line.contains("TypeError") || line.contains("SyntaxError");
            if in_error {
                found.push(line.to_owned());
            }
        } else if in_error
            && !line.starts_with('[')
            && let Some(last) = found.last_mut()
        {
            last.push('\n');
            last.push_str(line);
        }
    }
    found
}

/// luau-lsp, or `None` once the skip is said; with `NEOC_REQUIRE_LUAU_LSP` set a missing luau-lsp fails the test.
fn luau_lsp_or_skip(what_was_not_done: &str) -> Option<PathBuf> {
    let tool = luau_lsp();
    if tool.is_none() {
        let message = "luau-lsp is not installed (looked on PATH and at ~/.local/bin/luau-lsp)";
        assert!(
            std::env::var_os("NEOC_REQUIRE_LUAU_LSP").is_none(),
            "{message}, and NEOC_REQUIRE_LUAU_LSP is set: a skipped check is not a pass"
        );
        // written to the stream itself: the harness captures `println!` of a test that passes, and a skip is said
        let said = format!("strict_luau SKIPPED: {message}; {what_was_not_done}\n");
        std::io::Write::write_all(&mut std::io::stderr(), said.as_bytes()).expect("stderr is written");
    }
    tool
}

/// luau-lsp's analysis of `files` from `folder`, the way an editor set up as `neoc init` sets it up: the globals
/// file as definitions, the new solver, modules through the nearest `.luaurc`. Its status and its whole output.
fn analyze(tool: &Path, folder: &Path, files: &[PathBuf]) -> (std::process::Output, String) {
    let definitions = Path::new(env!("CARGO_MANIFEST_DIR")).join("types").join(neoc_types::GLOBALS);
    let run = Command::new(tool)
        .current_dir(folder)
        .args(["analyze", "--formatter=plain", "--platform=standard", "--flag:LuauSolverV2=true"])
        .arg(format!("--definitions:@neoc={}", definitions.display()))
        .args(files)
        .output()
        .unwrap_or_else(|error| panic!("{} did not start: {error}", tool.display()));
    let output = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    (run, output)
}

/// Scripts that misuse an API, each with the line the checker must refuse. Every one would type-check if the
/// definitions it uses went loose (a return became `any`, a read-only property writable, a fallible result
/// non-optional), so this fails when a definition stops checking what it promises.
const REFUSED: &[(&str, &str, u32)] = &[
    (
        "readonly.luau",
        "local url = require(\"@neoc/url\")\nlocal u = assert(url.parse(\"https://example.com\"))\nu.scheme = \"http\"\n",
        3,
    ),
    ("returns.luau", "local base64 = require(\"@neoc/base64\")\nlocal n: number = base64.encode(\"x\")\n", 2),
    ("arguments.luau", "local base64 = require(\"@neoc/base64\")\nlocal _ = base64.encode(1)\n", 2),
    ("members.luau", "local base64 = require(\"@neoc/base64\")\nlocal _ = base64.no_such_function()\n", 2),
    (
        "fallible.luau",
        "local base64 = require(\"@neoc/base64\")\nlocal s: string = base64.decode(\"aGk=\")\n",
        2,
    ),
    ("lute.luau", "local fs = require(\"@lute/fs\")\nlocal n: number = fs.exists(\"x\")\n", 2),
    ("assert.luau", "local s: string = assert(tonumber(\"1\"))\n", 1),
];

/// The same APIs used as they are meant to be: no error.
const ACCEPTED: &str = "\
local url = require(\"@neoc/url\")
local base64 = require(\"@neoc/base64\")
local task = require(\"@neoc/task\")
local u = assert(url.parse(\"https://example.com\"))
local scheme: string = u.scheme
local encoded: string = base64.encode(scheme)
local decoded: string? = base64.decode(encoded)
-- a task's body may return nothing, one value or several
local _ = task.spawn(function() end)
local _ = task.spawn(function()
\treturn decoded
end)
local _ = task.spawn(function()
\treturn 1, 2
end)
-- assert returns every argument it was given, with the first no longer nil
local first: number, last: number? = assert(string.find(\"abc\", \"b\"))
local _ = base64.encode(assert(decoded))
local _ = { first, last }
";

#[test]
fn the_definitions_refuse_misuse_and_accept_use() {
    let Some(tool) = luau_lsp_or_skip("the definitions were not checked against misuse") else {
        return;
    };
    let types = Path::new(env!("CARGO_MANIFEST_DIR")).join("types");
    let folder = tempfile::tempdir().expect("a temporary folder");
    let luaurc = serde_json::json!({
        "languageMode": "strict",
        "aliases": {
            "neoc": types.join("neoc").display().to_string(),
            "lute": types.join("lute").display().to_string(),
        },
    });
    std::fs::write(folder.path().join(".luaurc"), luaurc.to_string()).expect("the .luaurc is written");
    let mut files = Vec::new();
    for (name, text, _) in REFUSED {
        let path = folder.path().join(name);
        std::fs::write(&path, format!("{STRICT}\n{text}")).expect("a script is written");
        files.push(path);
    }
    let accepted = folder.path().join("accepted.luau");
    std::fs::write(&accepted, format!("{STRICT}\n{ACCEPTED}")).expect("a script is written");
    files.push(accepted);

    let (_, output) = analyze(&tool, folder.path(), &files);
    let found = errors(&output);
    for (name, text, line) in REFUSED {
        // the script's first line is `--!strict`, so its line `n` is the file's line `n + 1`
        let at = format!("{name}:{}:", line + 1);
        assert!(
            found.iter().any(|error| error.contains(&at)),
            "{name} type-checked, but the definitions should refuse its line {line}:\n{text}\nluau-lsp said:\n{output}"
        );
    }
    let in_accepted: Vec<&String> = found.iter().filter(|error| error.contains("accepted.luau:")).collect();
    assert!(in_accepted.is_empty(), "correct use was refused:\n{in_accepted:#?}");
}

#[test]
fn every_script_starts_with_strict() {
    let loose = not_strict(&scripts());
    assert!(loose.is_empty(), "the first line of these scripts is not `{STRICT}`: {}", loose.join(", "));
}

#[test]
fn every_script_type_checks_in_strict_mode() {
    let Some(tool) = luau_lsp_or_skip("the scripts were not type-checked") else {
        return;
    };
    let (run, output) = analyze(&tool, &scripts_dir(), &scripts());
    let found = errors(&output);
    assert!(
        found.is_empty(),
        "{} error(s) in strict mode against the generated type definitions:\n{}",
        found.len(),
        found.join("\n")
    );
    // luau-lsp ends with 0 when it found nothing; anything else with no finding is luau-lsp itself failing
    assert!(run.status.success() || output.contains(": ("), "luau-lsp failed ({}):\n{output}", run.status);
}

#[test]
fn only_type_and_syntax_errors_are_kept_with_their_continuation() {
    let output = "[WARN] a note\n\
                  a.luau:3:1-4: (W0) TypeError: Expected this to be\n\
                  \t'string'\n\
                  but got\n\
                  \t'number'\n\
                  a.luau:9:1-4: (W1) LocalUnused: Variable 'x' is never used\n\
                  \tnot part of an error\n\
                  b.luau:1:1: (E0) SyntaxError: Expected identifier\n";
    let found = errors(output);
    assert_eq!(found.len(), 2);
    assert_eq!(
        found[0],
        "a.luau:3:1-4: (W0) TypeError: Expected this to be\n\t'string'\nbut got\n\t'number'"
    );
    assert_eq!(found[1], "b.luau:1:1: (E0) SyntaxError: Expected identifier");
}

/// The `.luaurc` beside the scripts (and beside the CLI's fixture) points `@neoc` and `@lute` at the committed type
/// definitions, so they are typed as a project `neoc init` wrote is. It is not at the repository's root: the module kit
/// refuses a root `.luaurc` that declares an alias in a reserved namespace, as a module project must not.
#[test]
fn the_luaurc_beside_the_scripts_points_at_the_type_definitions() {
    let types = Path::new(env!("CARGO_MANIFEST_DIR")).join("types");
    for folder in [scripts_dir(), syntax_fixture().parent().expect("the fixture's folder").to_path_buf()] {
        let path = folder.join(".luaurc");
        let luaurc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("a .luaurc")).expect("JSON");
        for (alias, name) in [("neoc", neoc_types::NEOC), ("lute", neoc_types::LUTE)] {
            let target = luaurc["aliases"][alias]
                .as_str()
                .unwrap_or_else(|| panic!("{} aliases {alias}", path.display()));
            let reached = std::fs::canonicalize(folder.join(target)).expect("the alias names a folder");
            assert_eq!(
                reached,
                std::fs::canonicalize(types.join(name)).expect("the types"),
                "{}",
                path.display()
            );
        }
    }
}

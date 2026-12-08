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

/// The repository's root.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The tag that leaves a scenario's scripts out of the strict check: they are not meant to type-check (a syntax fault,
/// a wrong call the runtime must refuse, a script that is not Luau the checker reads). Each is said with its reason in
/// a comment above the tag.
const UNTYPED: &str = "untyped";

/// The `.feature` files the `neoc` suite runs: every `features/` folder under `crates/`.
fn feature_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if path.is_dir() {
                if name != "target" && name != "lute" && !name.to_string_lossy().starts_with('.') {
                    walk(&path, found);
                }
            } else if path.extension().is_some_and(|ext| ext == "feature")
                && path.parent().and_then(Path::file_name).is_some_and(|parent| parent == "features")
            {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(&repository().join("crates"), &mut found);
    found.sort();
    found
}

/// One run of a scenario (one row of its examples): where it is, and the Luau files and `.luaurc`s it writes with
/// `a file `<path>` containing:`, the background's first.
struct Case {
    origin: String,
    files: Vec<(String, String)>,
}

/// Every run of every scenario of `feature` that writes a script, and how many were left out as `@untyped`.
fn cases(feature: &Path) -> (Vec<Case>, usize) {
    let parsed = gherkin::Feature::parse_path(feature, gherkin::GherkinEnv::default())
        .unwrap_or_else(|error| panic!("{} does not parse: {error}", feature.display()));
    let shown = feature.strip_prefix(repository()).unwrap_or(feature).display().to_string();
    let untyped = |tags: &[String]| tags.iter().any(|tag| tag.trim_start_matches('@') == UNTYPED);
    let mut groups = vec![(parsed.background.as_ref(), &parsed.tags, &parsed.scenarios)];
    for rule in &parsed.rules {
        groups.push((rule.background.as_ref().or(parsed.background.as_ref()), &rule.tags, &rule.scenarios));
    }
    let (mut found, mut left_out) = (Vec::new(), 0);
    for (background, group_tags, scenarios) in groups {
        for scenario in scenarios {
            let steps: Vec<&gherkin::Step> =
                background.into_iter().flat_map(|b| &b.steps).chain(&scenario.steps).collect();
            let writes = |step: &gherkin::Step| {
                step.value.starts_with("a file `")
                    && step.value.ends_with("` containing:")
                    && step.docstring.is_some()
            };
            if !steps.iter().any(|step| writes(step)) {
                continue;
            }
            if untyped(&parsed.tags) || untyped(group_tags) || untyped(&scenario.tags) {
                left_out += 1;
                continue;
            }
            // a scenario outline runs once per row of its examples, with `<column>` replaced
            let mut rows: Vec<Vec<(String, String)>> = Vec::new();
            for examples in scenario.examples.iter().filter(|examples| !untyped(&examples.tags)) {
                let Some(table) = &examples.table else { continue };
                let Some((header, body)) = table.rows.split_first() else { continue };
                for row in body {
                    rows.push(header.iter().map(|h| format!("<{h}>")).zip(row.iter().cloned()).collect());
                }
            }
            if rows.is_empty() {
                rows.push(Vec::new());
            }
            for (n, row) in rows.iter().enumerate() {
                let fill =
                    |text: &str| row.iter().fold(text.to_owned(), |text, (from, to)| text.replace(from, to));
                let mut files: Vec<(String, String)> = Vec::new();
                for step in steps.iter().filter(|step| writes(step)) {
                    let path = fill(&step.value["a file `".len()..step.value.len() - "` containing:".len()]);
                    let name = path.rsplit('/').next().unwrap_or(&path);
                    // `.config.luau` is a Luau configuration file, not a script
                    let script = is_luau(&path) && name != ".config.luau";
                    if script || name == ".luaurc" {
                        files.retain(|(p, _)| *p != path);
                        // written as the suite writes it: the parser keeps the line breaks that open and close the doc string
                        let text = step.docstring.as_deref().unwrap_or_default().trim_matches('\n');
                        files.push((path, fill(&format!("{text}\n"))));
                    }
                }
                if files.iter().any(|(path, _)| is_luau(path)) {
                    let at = if rows.len() > 1 { format!(" (example {})", n + 1) } else { String::new() };
                    found.push(Case {
                        origin: format!("{shown}:{} {}{at}", scenario.position.line, scenario.name),
                        files,
                    });
                }
            }
        }
    }
    (found, left_out)
}

/// A `.luaurc` the check writes for a case: strict, with `@neoc` and `@lute` at the committed definitions, on top of
/// the one the scenario writes itself (its aliases kept).
fn luaurc(own: Option<&str>) -> String {
    let types = Path::new(env!("CARGO_MANIFEST_DIR")).join("types");
    let mut config: serde_json::Value =
        own.and_then(|text| serde_json::from_str(text).ok()).unwrap_or_else(|| serde_json::json!({}));
    if !config.is_object() {
        config = serde_json::json!({});
    }
    config["languageMode"] = serde_json::json!("strict");
    if !config["aliases"].is_object() {
        config["aliases"] = serde_json::json!({});
    }
    config["aliases"]["neoc"] = serde_json::json!(types.join("neoc").display().to_string());
    config["aliases"]["lute"] = serde_json::json!(types.join("lute").display().to_string());
    config.to_string()
}

/// luau-lsp's analysis, as [`analyze`] runs it, given at most `limit` to finish: a script that sends the checker into
/// a loop fails the check instead of hanging it.
fn analyze_within(tool: &Path, folder: &Path, files: &[PathBuf], limit: std::time::Duration) -> String {
    let definitions = Path::new(env!("CARGO_MANIFEST_DIR")).join("types").join(neoc_types::GLOBALS);
    // the findings and luau-lsp's own notes apart, so that the two streams never cut into each other's lines
    let out = tempfile::NamedTempFile::new().expect("a temporary file");
    let notes = tempfile::NamedTempFile::new().expect("a temporary file");
    let mut child = Command::new(tool)
        .current_dir(folder)
        .args(["analyze", "--formatter=plain", "--platform=standard", "--flag:LuauSolverV2=true"])
        .arg(format!("--definitions:@neoc={}", definitions.display()))
        .args(files)
        .stdout(out.reopen().expect("the output file"))
        .stderr(notes.reopen().expect("the notes file"))
        .spawn()
        .unwrap_or_else(|error| panic!("{} did not start: {error}", tool.display()));
    let deadline = std::time::Instant::now() + limit;
    while child.try_wait().expect("luau-lsp is waited for").is_none() {
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("luau-lsp did not finish within {limit:?}: a script sends it into a loop");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let notes = std::fs::read_to_string(notes.path()).unwrap_or_default();
    let notes: Vec<&str> = notes.lines().filter(|line| !line.starts_with("[INFO]")).collect();
    format!("{}{}", std::fs::read_to_string(out.path()).unwrap_or_default(), notes.join("\n"))
}

/// Criterion 4 of story 032: every script a feature runs type-checks in strict mode against the definitions, so no
/// runtime call in them is unknown (a missing function, a wrong argument) or hands back `any` (no result is: see the
/// generator's `no_runtime_call_returns_any`). A scenario's scripts are checked together, as they run, each run of a
/// scenario outline with its row filled in. `@untyped` scenarios are left out and counted.
#[test]
fn every_feature_script_type_checks_in_strict_mode() {
    let Some(tool) = luau_lsp_or_skip("the feature scripts were not type-checked") else {
        return;
    };
    let root = tempfile::tempdir().expect("a temporary folder");
    let (mut all, mut left_out) = (Vec::new(), 0);
    for feature in feature_files() {
        let (found, skipped) = cases(&feature);
        all.extend(found);
        left_out += skipped;
    }
    assert!(all.len() > 100, "only {} scenarios with scripts were found", all.len());
    let mut files = Vec::new();
    let mut loose = Vec::new();
    for (n, case) in all.iter().enumerate() {
        let dir = root.path().join(format!("{n:04}"));
        let own = case.files.iter().find(|(path, _)| path == ".luaurc").map(|(_, text)| text.as_str());
        std::fs::create_dir_all(&dir).expect("a case folder");
        std::fs::write(dir.join(".luaurc"), luaurc(own)).expect("the .luaurc is written");
        for (path, text) in case.files.iter().filter(|(path, _)| path != ".luaurc") {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
            std::fs::write(&file, text).expect("a script is written");
            if is_luau(path) {
                let mode = text.lines().next().unwrap_or_default().trim();
                if mode == "--!nocheck" || mode == "--!nonstrict" {
                    loose.push(format!("{}: {path} starts with {mode}", case.origin));
                }
                files.push(PathBuf::from(format!("{n:04}")).join(path));
            }
        }
    }
    let output = analyze_within(&tool, root.path(), &files, std::time::Duration::from_secs(300));
    let found: Vec<String> = errors(&output)
        .into_iter()
        .map(|error| {
            let case = error.get(..4).and_then(|n| n.parse::<usize>().ok()).and_then(|n| all.get(n));
            case.map_or(error.clone(), |case| format!("{}\n  {}", case.origin, &error[5..]))
        })
        .chain(loose)
        .collect();
    let said = format!(
        "strict check of feature scripts: {} scenario runs checked, {left_out} scenarios left out as @{UNTYPED}\n",
        all.len()
    );
    std::io::Write::write_all(&mut std::io::stderr(), said.as_bytes()).expect("stderr is written");
    assert!(
        found.is_empty(),
        "{} error(s) in the feature scripts in strict mode against the generated type definitions:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// A Luau script, by its extension as the runtime reads it (`.luau`, in lower case).
fn is_luau(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|ext| ext == "luau")
}

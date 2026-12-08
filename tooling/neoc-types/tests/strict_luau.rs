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
/// file as definitions, the new solver, modules through the nearest `.luaurc`. Its exit code and its findings; it fails
/// when the analyzer is unwell (see [`analyze_within`]).
fn analyze(tool: &Path, folder: &Path, files: &[PathBuf]) -> (i32, String) {
    analyze_within(tool, folder, files, std::time::Duration::from_secs(300))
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
    // `package.loadlib(path, "*")` only links the library: its result is `true`, never a function to call
    ("loadlib.luau", "local linked = package.loadlib(\"lib.so\", \"*\")\nif linked then linked() end\n", 2),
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
-- package.loadlib links with \"*\" and answers true, or opens a function; a failure names its stage
local linked: true? = package.loadlib(\"lib.so\", \"*\")
local open, why, stage = package.loadlib(\"lib.so\", \"luaopen_lib\")
if open then
\topen()
elseif stage == \"absent\" or stage == \"open\" or stage == \"init\" then
\tlocal _: string? = why
end
local _ = linked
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
    let (code, output) = analyze(&tool, &scripts_dir(), &scripts());
    let found = errors(&output);
    assert!(
        found.is_empty(),
        "{} error(s) in strict mode against the generated type definitions:\n{}",
        found.len(),
        found.join("\n")
    );
    // luau-lsp ends with 0 when it found nothing; anything else with no finding is luau-lsp itself failing
    assert!(code == 0 || output.contains(": ("), "luau-lsp failed (exit code {code}):\n{output}");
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

/// The scripts a step hands the runtime, each as the path it is checked at and its text (before an outline's row fills
/// them in), read from the step as `crates/neoc/tests/features.rs` reads it:
///
/// - a file it writes (`a file `<path>` containing:`, `these files each return their own path: ...`, `the example
///   script `<name>` from the Lute compatibility examples`);
/// - a file in a zip archive it writes (`a zip archive `<archive>` holding the file `<path>` containing:`), checked at
///   `<archive>/<path>`, so that what the file requires beside it is beside it;
/// - an inline snippet neoc runs (`-e <source>` or `--eval <source>` among the words of `I run neoc ...`, `I start
///   neoc ...`, `I have run neoc ...` or `` neoc runs `...` with ... ``, split as the runner splits them), checked as
///   `eval-<n>-<k>.luau` in the folder it runs from, `n` the step's place in the scenario.
///
/// A step that carries text this does not know (a doc string under a step that is neither a script nor what a run
/// prints or reads) fails the check, as does a `-e` with no source after it: no form of script goes unchecked unseen.
fn written(step: &gherkin::Step, n: usize, fill: &dyn Fn(&str) -> String) -> Vec<(String, String)> {
    // written as the suite writes it: the parser keeps the line breaks that open and close the doc string
    let doc = || step.docstring.as_deref().map(|text| format!("{}\n", text.trim_matches('\n')));
    let value = step.value.as_str();
    if let Some(path) = value.strip_prefix("a file `").and_then(|rest| rest.strip_suffix("` containing:")) {
        return doc().map(|text| (path.to_owned(), text)).into_iter().collect();
    }
    if let Some((archive, path)) = value
        .strip_prefix("a zip archive `")
        .and_then(|rest| rest.strip_suffix("` containing:"))
        .and_then(|rest| rest.split_once("` holding the file `"))
    {
        return doc().map(|text| (format!("{archive}/{path}"), text)).into_iter().collect();
    }
    if let Some(paths) = value.strip_prefix("these files each return their own path: ") {
        return paths.split(", ").map(|path| (path.to_owned(), format!("return \"{path}\"\n"))).collect();
    }
    if let Some(name) = value
        .strip_prefix("the example script `")
        .and_then(|rest| rest.strip_suffix("` from the Lute compatibility examples"))
    {
        // an outline names the script in its rows: read the one this run names
        let name = fill(name);
        if name.contains('<') {
            // not filled in: only whether the step hands over a script was asked
            return vec![(name, String::new())];
        }
        let source = repository().join("crates/neoc/features/lute").join(&name);
        let text =
            std::fs::read_to_string(&source).unwrap_or_else(|why| panic!("{}: {why}", source.display()));
        return vec![(name, text)];
    }
    let command = ["I run ", "I start ", "I have run "]
        .iter()
        .find_map(|prefix| value.strip_prefix(prefix))
        .map(|rest| if value.starts_with("I have run ") { format!("neoc {rest}") } else { rest.to_owned() })
        .or_else(|| {
            value
                .strip_prefix("neoc runs `")
                .and_then(|rest| rest.split_once('`'))
                .map(|(args, _)| format!("neoc {args}"))
        });
    if let Some(command) = command {
        let words = words(&command);
        let is_neoc = words.first().is_some_and(|program| program.rsplit('/').next() == Some("neoc"));
        let mut found = Vec::new();
        let mut rest = words.iter().skip(1);
        while let Some(word) = rest.next() {
            if is_neoc && (word == "-e" || word == "--eval") {
                let source =
                    rest.next().unwrap_or_else(|| panic!("`{value}`: {word} with no source after it"));
                found.push((format!("eval-{n}-{}.luau", found.len()), format!("{source}\n")));
            }
        }
        return found;
    }
    let reads_or_prints =
        ["stdout ", "stderr ", "standard input holds:", "Lute's reporter shows", "luau-lsp finds"];
    assert!(
        step.docstring.is_none() || reads_or_prints.iter().any(|prefix| value.starts_with(prefix)),
        "the step `{value}` carries text the strict check does not know: say in `written` whether it is a script"
    );
    Vec::new()
}

/// The words of `line` as the feature runner splits them (`words` in `crates/neoc/tests/features.rs`): as a shell
/// would, `'single'` and `"double"` quotes keeping spaces together.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quote, mut started) = (Vec::new(), String::new(), None, false);
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '\'' | '"') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            (Some(_) | None, c) => word.push(c),
        }
    }
    if started || !word.is_empty() {
        out.push(word);
    }
    out
}

/// One run of a scenario (one row of its examples): where it is, and the Luau files and `.luaurc`s it writes or runs
/// (see [`written`]), the background's first.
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
            if steps.iter().enumerate().all(|(n, step)| written(step, n, &str::to_owned).is_empty()) {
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
                for (path, text) in steps.iter().enumerate().flat_map(|(n, step)| written(step, n, &fill)) {
                    let path = fill(&path);
                    let name = path.rsplit('/').next().unwrap_or(&path);
                    // `.config.luau` is a Luau configuration file, not a script
                    let script = is_script(&path) && name != ".config.luau";
                    if script || name == ".luaurc" {
                        files.retain(|(p, _)| *p != path);
                        files.push((path, fill(&text)));
                    }
                }
                if files.iter().any(|(path, _)| is_script(path)) {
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
/// a loop fails the check instead of hanging it. It fails too when the analyzer itself is unwell, so that a run that
/// checked nothing cannot pass: it crashed or was killed (no exit code, or one other than 0 or 1), it named a file it
/// could not read, or it said anything but `[INFO]` on its own (a definitions file it could not load, for one).
fn analyze_within(
    tool: &Path,
    folder: &Path,
    files: &[PathBuf],
    limit: std::time::Duration,
) -> (i32, String) {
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
    let status = loop {
        if let Some(status) = child.try_wait().expect("luau-lsp is waited for") {
            break status;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("luau-lsp did not finish within {limit:?}: a script sends it into a loop");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let output = std::fs::read_to_string(out.path()).unwrap_or_default();
    let notes = std::fs::read_to_string(notes.path()).unwrap_or_default();
    let unwell: Vec<&str> = notes
        .lines()
        .chain(output.lines())
        .filter(|line| {
            (line.starts_with('[') && !line.starts_with("[INFO]")) || line.starts_with("Cannot get ")
        })
        .collect();
    let code =
        status.code().unwrap_or_else(|| panic!("luau-lsp ended without an exit code ({status}): it crashed"));
    assert!(code == 0 || code == 1, "luau-lsp failed with exit code {code}:\n{notes}");
    assert!(unwell.is_empty(), "luau-lsp did not check cleanly:\n{}", unwell.join("\n"));
    (code, output)
}

/// The type and syntax errors in `files` under `root`, checked in one luau-lsp run with [`SENTINEL`] among them: it
/// fails when the sentinel's error is missing, since the analyzer then checked nothing.
fn checked(tool: &Path, root: &Path, mut files: Vec<PathBuf>) -> Vec<String> {
    let sentinel = root.join(SENTINEL.0);
    std::fs::create_dir_all(sentinel.parent().expect("a folder")).expect("the sentinel's folder is made");
    std::fs::write(&sentinel, SENTINEL.1).expect("the sentinel is written");
    // strict through its `.luaurc`, as every case is: luau-lsp reports nothing in it outside strict mode
    std::fs::write(sentinel.with_file_name(".luaurc"), luaurc(None))
        .expect("the sentinel's .luaurc is written");
    files.push(PathBuf::from(SENTINEL.0));
    let (code, output) = analyze_within(tool, root, &files, std::time::Duration::from_secs(300));
    let (sentinel, errors): (Vec<String>, Vec<String>) =
        errors(&output).into_iter().partition(|error| error.starts_with(SENTINEL.0));
    assert!(
        sentinel.len() == 1 && sentinel[0].contains("TypeError"),
        "luau-lsp did not report the sentinel's one error (exit code {code}), so it checked nothing:\n{output}"
    );
    errors
}

/// A script with one known error, checked with the rest under a strict `.luaurc`: when its error is missing, the
/// analyzer checked nothing, or not in strict mode.
const SENTINEL: (&str, &str) = ("sentinel/sentinel.luau", "local _: number = \"a string\"\n");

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
            if is_script(path) {
                let mode = text.lines().next().unwrap_or_default().trim();
                if mode == "--!nocheck" || mode == "--!nonstrict" {
                    loose.push(format!("{}: {path} starts with {mode}", case.origin));
                }
                for (line, code) in unchecked(text) {
                    loose
                        .push(format!("{}: {path}:{line} turns the check off with any: {code}", case.origin));
                }
                files.push(PathBuf::from(format!("{n:04}")).join(path));
            }
        }
    }
    let errors = checked(&tool, root.path(), files);
    let found: Vec<String> = errors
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

/// The lines of `script` whose code uses `any`, each with its number (from 1) and text: a value of type `any` takes
/// any call and any argument unchecked, so a checked script may not make one. A scenario that hands a call a wrong
/// value on purpose is `@untyped`, not checked here. What is not code does not count: comments and the text of strings.
/// The expressions interpolated into a backtick string are code, and count.
fn unchecked(script: &str) -> Vec<(usize, String)> {
    // where the lexer is: code (with the braces it opened, to find the `}` that ends an interpolation) or a string
    enum At {
        Code(usize),
        Quoted(char),
    }
    let lines: Vec<&str> = script.lines().collect();
    let mut code = vec![String::new(); lines.len().max(1)];
    let mut stack = vec![At::Code(0)];
    let chars: Vec<char> = script.chars().collect();
    let (mut i, mut line) = (0, 0);
    // the end of a long bracket (`[[`, `[==[`) opened at `from`, if one is: the index after its close
    let long_bracket = |from: usize| -> Option<(usize, usize)> {
        let level = chars[from + 1..].iter().take_while(|&&c| c == '=').count();
        (chars.get(from + 1 + level) == Some(&'[')).then(|| {
            let close: Vec<char> = std::iter::once(']')
                .chain(std::iter::repeat_n('=', level))
                .chain(std::iter::once(']'))
                .collect();
            let body = from + 2 + level;
            let end = (body..chars.len())
                .find(|&j| chars[j..].starts_with(&close))
                .map_or(chars.len(), |j| j + close.len());
            (end, chars[from..end].iter().filter(|&&c| c == '\n').count())
        })
    };
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        let nested = stack.len() > 1;
        match stack.last_mut() {
            Some(At::Code(depth)) => {
                if c == '-' && chars.get(i + 1) == Some(&'-') {
                    if chars.get(i + 2) == Some(&'[')
                        && let Some((end, breaks)) = long_bracket(i + 2)
                    {
                        (i, line) = (end, line + breaks);
                    } else {
                        while i < chars.len() && chars[i] != '\n' {
                            i += 1;
                        }
                    }
                    continue;
                }
                if c == '['
                    && let Some((end, breaks)) = long_bracket(i)
                {
                    code[line].push_str("\"\"");
                    (i, line) = (end, line + breaks);
                    continue;
                }
                match c {
                    '"' | '\'' | '`' => stack.push(At::Quoted(c)),
                    '{' => *depth += 1,
                    '}' if *depth == 0 && nested => {
                        // the end of an interpolation: back in its backtick string
                        stack.pop();
                    }
                    '}' => *depth = depth.saturating_sub(1),
                    _ => {}
                }
                code[line].push(c);
            }
            Some(At::Quoted(quote)) => {
                let quote = *quote;
                if c == '\\' {
                    i += 2;
                    continue;
                }
                if c == quote {
                    stack.pop();
                    code[line].push(c);
                } else if quote == '`' && c == '{' {
                    stack.push(At::Code(0));
                    code[line].push(c);
                }
            }
            None => break,
        }
        i += 1;
    }
    code.iter()
        .enumerate()
        .filter(|(_, text)| find_word(text, "any").is_some())
        .map(|(n, _)| (n + 1, lines.get(n).map_or_else(String::new, |line| line.trim().to_owned())))
        .collect()
}

/// Where `word` first stands on its own in `text` (not inside a longer name).
fn find_word(text: &str, word: &str) -> Option<usize> {
    let name = |c: char| c.is_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(i) = text[from..].find(word).map(|i| i + from) {
        let before = text[..i].chars().next_back().is_some_and(name);
        let after = text[i + word.len()..].chars().next().is_some_and(name);
        if !before && !after {
            return Some(i);
        }
        from = i + word.len();
    }
    None
}

/// A script the runtime runs, by its extension as the runtime reads it: `.luau` or `.lua`, in lower case. neoc runs a
/// `.lua` file as Luau, so it is checked as Luau.
fn is_script(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|ext| ext == "luau" || ext == "lua")
}

/// Criterion 4 of story 032, for the example projects under `examples/`: every script in each (`*.luau`, `*.lua`)
/// type-checks in strict mode against the definitions. A library the example's README loads through `package.path`
/// (`LUA_PATH="../text_utils/?.luau;;"`) is put beside the scripts, as copying it there would, so that luau-lsp finds it
/// where `require` does. A module luau-lsp cannot find at all (a native library, a `NeoCloud` module) must be given its
/// type where it is required (`require("fast_hash") :: FastHash`): luau-lsp's "Unknown require" is let through on such a
/// line only, so no call on what it returns goes unchecked.
#[test]
fn every_example_script_type_checks_in_strict_mode() {
    let Some(tool) = luau_lsp_or_skip("the examples were not type-checked") else {
        return;
    };
    let root = tempfile::tempdir().expect("a temporary folder");
    let mut projects: Vec<PathBuf> = std::fs::read_dir(repository().join("examples"))
        .expect("the examples folder")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    projects.sort();
    let mut files = Vec::new();
    let mut loose = Vec::new();
    let mut checked_projects = 0;
    for project in &projects {
        let name = project.file_name().expect("a project folder").to_string_lossy().into_owned();
        let into = root.path().join(&name);
        let scripts = scripts_beside(project);
        if scripts.is_empty() {
            continue;
        }
        std::fs::create_dir_all(&into).expect("the project's folder is made");
        std::fs::write(into.join(".luaurc"), luaurc(None)).expect("the .luaurc is written");
        for script in &scripts {
            let file = script.file_name().expect("a script");
            let text = std::fs::read_to_string(script).expect("the script is read");
            for (line, code) in unchecked(&text) {
                loose.push(format!(
                    "{name}/{}:{line} turns the check off with any: {code}",
                    file.to_string_lossy()
                ));
            }
            std::fs::copy(script, into.join(file)).expect("the script is copied");
            files.push(PathBuf::from(&name).join(file));
        }
        let readme = std::fs::read_to_string(project.join("README.md")).unwrap_or_default();
        for path in
            readme.split("LUA_PATH=\"").skip(1).filter_map(|rest| rest.split_once('"')).map(|(path, _)| path)
        {
            for folder in path.split(';').filter_map(|template| template.strip_suffix("/?.luau")) {
                for library in scripts_beside(&project.join(folder)) {
                    let beside = into.join(library.file_name().expect("a library"));
                    if !beside.exists() {
                        std::fs::copy(&library, beside).expect("the library is copied");
                    }
                }
            }
        }
        checked_projects += 1;
    }
    assert!(checked_projects >= 5, "only {checked_projects} example projects with scripts were found");
    let found: Vec<String> = checked(&tool, root.path(), files)
        .into_iter()
        .filter(|error| {
            !(error.contains("TypeError: Unknown require") && typed_where_required(root.path(), error))
        })
        .chain(loose)
        .collect();
    let said = format!("strict check of examples: {checked_projects} projects checked\n");
    std::io::Write::write_all(&mut std::io::stderr(), said.as_bytes()).expect("stderr is written");
    assert!(
        found.is_empty(),
        "{} error(s) in the example scripts in strict mode against the generated type definitions:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The Luau and Lua scripts directly in `folder`, in name order.
fn scripts_beside(folder: &Path) -> Vec<PathBuf> {
    let mut scripts: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_or_else(|_| Vec::new(), |entries| entries.flatten().map(|entry| entry.path()).collect());
    scripts
        .retain(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "luau" || ext == "lua"));
    scripts.sort();
    scripts
}

/// Whether the line an error (`<file>:<line>:...`) is on gives the `require` there its type (`require("x") :: T`).
fn typed_where_required(root: &Path, error: &str) -> bool {
    let mut parts = error.splitn(3, ':');
    let (Some(file), Some(line)) = (parts.next(), parts.next().and_then(|line| line.parse::<usize>().ok()))
    else {
        return false;
    };
    let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
    text.lines().nth(line.saturating_sub(1)).is_some_and(|line| line.contains("\") :: "))
}

#[test]
fn any_in_the_code_of_a_checked_script_is_found_and_nowhere_else() {
    let script = "f(12 :: any)\n\
                  local g = f :: (...any) -> ...any\n\
                  local function k(x: any) end\n\
                  print(`sent {ws:send(1 :: any)} and {\"any\"}`)\n\
                  print(\"any\", 'any', `any {1}`) -- any here is prose\n\
                  local many, anything = 1, 2\n\
                  --[[ any\n\
                  any ]] local s = [[\n\
                  any ]]\n\
                  print(`{ { a = 1 } } then {nested :: any}`)\n";
    let found: Vec<usize> = unchecked(script).into_iter().map(|(line, _)| line).collect();
    assert_eq!(found, vec![1, 2, 3, 4, 10]);
}

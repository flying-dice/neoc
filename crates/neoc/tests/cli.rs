//! Integration tests driving the `neoc` binary: `run` of Lua scripts, globs and
//! `--eval`, the test-runner summary, and the refusal of retired `.neoc` source.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::tempdir;

const BIN: &str = env!("CARGO_BIN_EXE_neoc");

fn write(dir: &Path, name: &str, src: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    fs::write(&path, src).unwrap();
    path
}

#[test]
fn run_lua_script_executes() {
    let dir = tempdir().unwrap();
    let src = write(dir.path(), "app.lua", "print(\"ran lua\")\n");

    let out = Command::new(BIN).arg("run").arg(&src).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ran lua");
}

/// The authoring language, end to end: `tests/fixtures/syntax.luau` is type-checked in strict mode against the
/// generated declarations and is run here by `neoc run`, with type annotations, a
/// type alias, a generic function, `continue`, compound assignment, string interpolation and an `if` expression, and
/// typed values of the modules it requires (`std:time`, `lib:url`, `lib:semver`, `lib:json`).
#[test]
fn run_a_typed_luau_script_with_annotations_interpolation_and_continue() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/syntax.luau");
    let out = Command::new(BIN)
        .args(["run", "--allow", "std:time,lib:url,lib:semver,lib:json"])
        .arg(&script)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // `continue` skips "a"; `total += #word * index` is 2 * 2 + 3 * 3; the string is interpolated; the version,
    // the host and the 30 second budget come from typed module values; the buffer holds 258 little-endian (its
    // second byte is 1) and then "neoc"
    // (`print` writes the platform's line ending)
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
        "total 13 is big\nexample.com\tv1.2.3\t30\n8\t1\tneoc\n"
    );
}

/// A script that is wrong the way the declarations flag it still runs: types are not checked at run time, and
/// nothing about the annotations changes what the engine does.
#[test]
fn annotations_are_not_checked_at_run_time() {
    let dir = tempdir().unwrap();
    let src = write(
        dir.path(),
        "lie.luau",
        "local n: number = \"not a number\"\nprint(`{n}`)\n",
    );
    let out = Command::new(BIN).arg("run").arg(&src).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "not a number");
}

/// LuaJIT's loader skipped a first `#` line and a UTF-8 byte-order mark; Luau's lexer rejects both, so neoc's chunk
/// loader (`neoc_vm::load_source`) does it: an executable script and a file saved with a BOM keep running, and an
/// error on line 3 of a file with a shebang still says line 3.
#[test]
fn run_lua_script_with_a_shebang_or_a_bom_executes_and_keeps_its_line_numbers() {
    let dir = tempdir().unwrap();
    for (name, source) in [
        (
            "shebang.lua",
            "#!/usr/bin/env neoc\nprint(\"shebang ok\")\n",
        ),
        ("bom.lua", "\u{feff}print(\"bom ok\")\n"),
        (
            "both.lua",
            "\u{feff}#!/usr/bin/env neoc\nprint(\"both ok\")\n",
        ),
    ] {
        let src = write(dir.path(), name, source);
        let out = Command::new(BIN).arg("run").arg(&src).output().unwrap();
        assert!(
            out.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            String::from_utf8_lossy(&out.stdout).contains(" ok"),
            "{name}"
        );
    }
    let src = write(
        dir.path(),
        "line3.lua",
        "#!/usr/bin/env neoc\nlocal x = 1\nerror(\"on line 3\")\n",
    );
    let out = Command::new(BIN).arg("run").arg(&src).output().unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains(":3: on line 3"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `neoc run` builds its runtime with `neoc_vm::VM_THREAD_STACK` and runs the script on a worker: a script that
/// recurses to Luau's 200-level C limit through Rust host functions ends in an error it can catch, in a debug build
/// too (on tokio's 2 MiB workers, or the main thread, a `lib:cache` `on_evict` that re-enters the cache aborts the
/// process there).
#[test]
fn run_survives_recursion_through_rust_host_functions_on_its_own_threads() {
    let dir = tempdir().unwrap();
    let src = write(
        dir.path(),
        "nest.lua",
        r#"local cache
local evicted = 0
cache = require("lib:cache").Cache.new(1, nil, function() evicted = evicted + 1 cache:set("k" .. evicted, evicted) end)
cache:set("a", 1)
local ok = pcall(function() cache:set("b", 2) end)
print("on_evict", ok, evicted > 100)
"#,
    );
    let out = Command::new(BIN)
        .args(["run", "--allow", "lib:cache"])
        .arg(&src)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "status {:?}\nstdout: {stdout}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("on_evict\tfalse\ttrue"), "{stdout}");
}

#[test]
fn run_passes_script_args_as_neoc_args() {
    let dir = tempdir().unwrap();
    let src = write(
        dir.path(),
        "args.lua",
        "print(_NEOC_ARGS[1] .. \",\" .. _NEOC_ARGS[2])\n",
    );

    let out = Command::new(BIN)
        .arg("run")
        .arg(&src)
        .arg("--")
        .arg("a")
        .arg("b")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "a,b");
}

#[test]
fn run_glob_runs_every_match() {
    let dir = tempdir().unwrap();
    write(dir.path(), "a.lua", "print(\"from a\")\n");
    write(dir.path(), "b.lua", "print(\"from b\")\n");

    let pattern = format!("{}/*.lua", dir.path().display());
    let out = Command::new(BIN).arg("run").arg(&pattern).output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("from a") && stdout.contains("from b"),
        "{stdout}"
    );
}

#[test]
fn run_glob_with_no_match_is_an_error() {
    let dir = tempdir().unwrap();
    let pattern = format!("{}/none-*.lua", dir.path().display());

    let out = Command::new(BIN).arg("run").arg(&pattern).output().unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("no matches for pattern"),
        "stderr: {stderr}"
    );
}

/// A pattern whose regex is too big for the engine (a thousand nested braces) is an invalid pattern, not a crash.
#[test]
fn run_glob_too_large_to_compile_is_an_error_not_a_crash() {
    let dir = tempdir().unwrap();
    let pattern = format!("{}a{}*", "{".repeat(1000), "}".repeat(1000));

    let out = Command::new(BIN)
        .current_dir(dir.path())
        .arg("run")
        .arg(&pattern)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("invalid pattern"), "stderr: {stderr}");
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
}

#[test]
fn run_neoc_path_is_rejected_with_a_plain_message() {
    let dir = tempdir().unwrap();
    let src = write(dir.path(), "app.neoc", "fn main() {}\n");

    let out = Command::new(BIN).arg("run").arg(&src).output().unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("runs Lua (`.lua`) scripts only"),
        "stderr: {stderr}"
    );
}

#[test]
fn run_neoc_path_among_lua_paths_runs_nothing() {
    let dir = tempdir().unwrap();
    let ok = write(dir.path(), "a.lua", "print(\"must not run\")\n");
    let old = write(dir.path(), "old.neoc", "fn main() {}\n");

    let out = Command::new(BIN)
        .arg("run")
        .arg(&ok)
        .arg(&old)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("must not run"),
        "no script may run when a `.neoc` path is given: {stdout}"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("old.neoc"), "stderr: {stderr}");
}

#[test]
fn run_runtime_fault_names_the_script_and_cause() {
    let dir = tempdir().unwrap();
    write(dir.path(), "fault.lua", "local n = explode()\n");

    // Relative path: Lua truncates a long chunk name in its error text.
    let out = Command::new(BIN)
        .arg("run")
        .arg("fault.lua")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("fault.lua")
            // Luau names no global: "attempt to call a nil value" (LuaJIT said "global 'explode'")
            && stderr.contains("attempt to call a nil value"),
        "stderr: {stderr}"
    );
}

#[test]
fn run_eval_executes_inline_lua() {
    let out = Command::new(BIN)
        .arg("run")
        .arg("-e")
        .arg(r#"print("from lua eval")"#)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "from lua eval");
}

#[test]
fn run_eval_fault_reports_eval_chunk() {
    let out = Command::new(BIN)
        .arg("run")
        .arg("--eval")
        .arg("explode()")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("<eval>"), "stderr: {stderr}");
}

#[test]
fn run_eval_conflicts_with_paths() {
    // `--eval` and file paths are mutually exclusive: one source of program
    // text, not two.
    let out = Command::new(BIN)
        .arg("run")
        .arg("-e")
        .arg("print(1)")
        .arg("script.lua")
        .output()
        .unwrap();
    assert!(!out.status.success());
}

/// `lib:compile` bundles a script into a standalone executable; running it
/// passes its arguments through as `_NEOC_ARGS`, with no subcommand.
#[test]
fn compile_bundle_runs_standalone_with_arguments() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "main.lua",
        "#!/usr/bin/env neoc\nprint(\"standalone:\" .. #_NEOC_ARGS .. \":\" .. table.concat(_NEOC_ARGS, \",\"))\n",
    );
    // `bundle` writes exactly the path it is given, so name the output as the
    // platform expects an executable.
    let app_name = if cfg!(windows) { "app.exe" } else { "app" };
    write(
        dir.path(),
        "build.lua",
        &format!(
            "local ok, err = require(\"lib:compile\").bundle({{ entrypoint = \"main.lua\", output = \"{app_name}\" }})\nassert(ok, err)\n"
        ),
    );

    let build = Command::new(BIN)
        .args(["run", "--allow", "lib:compile"])
        .arg("build.lua")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );

    let app = dir.path().join(app_name);
    let out = Command::new(&app).arg("one").arg("two").output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "standalone:2:one,two"
    );
}

// Luau bytecode is not verified when it is loaded — a crafted chunk escapes the sandbox — so
// `neoc run` loads `.lua` files as text only. The fixture is the compiled form of
// `return 7`: a version byte the text loader must refuse.
#[test]
fn run_lua_file_rejects_bytecode() {
    let dir = tempdir().unwrap();
    let dump = mlua::chunk::Compiler::new().compile("return 7").unwrap();
    let path = dir.path().join("payload.lua");
    fs::write(&path, dump).unwrap();

    let out = Command::new(BIN).arg("run").arg(&path).output().unwrap();
    assert!(!out.status.success(), "bytecode must not run");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("binary"), "got: {stderr}");
}

const FAILING_TEST: &str = "local _t = require(\"lib:test\")\n_t.test(\"fails\", function()\n  _t.expect(1):toBe(2)\nend)\n";

#[test]
fn run_test_lua_with_failing_expect_reports_and_exits_nonzero() {
    for name in ["foo.test.lua", "foo.spec.lua"] {
        let dir = tempdir().unwrap();
        let path = write(dir.path(), name, FAILING_TEST);

        let out = Command::new(BIN)
            .args(["run", "--allow", "lib:test"])
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{name} must exit 1");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains("0 passed, 1 failed"), "{name}: {stdout}");
    }
}

#[test]
fn run_non_test_suffix_is_not_summarised() {
    let dir = tempdir().unwrap();
    let path = write(dir.path(), "foo.test.txt", FAILING_TEST);

    let out = Command::new(BIN)
        .args(["run", "--allow", "lib:test"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(out.status.success(), "`.test.txt` must not be summarised");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("failed"), "got: {stdout}");
}

#[test]
fn run_kills_a_hung_test_after_the_per_test_timeout() {
    // NEOC-27: a test that never returns must fail fast and name the test,
    // not stall until the CI job timeout.
    let dir = tempdir().unwrap();
    let test = write(
        dir.path(),
        "hang.test.lua",
        "local t = require(\"lib:test\")\nt.test(\"spins forever\", function() while true do end end)\n",
    );

    let out = Command::new(BIN)
        .args(["run", "--allow", "lib:test"])
        .arg(&test)
        .env("NEOC_TEST_TIMEOUT_SECS", "1")
        .output()
        .unwrap();

    assert_eq!(out.status.code(), Some(124));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("spins forever"), "got: {stdout}");
    assert!(stdout.contains("timed out after 1s"), "got: {stdout}");
}

/// Starts `sh`, which starts a `sleep` of its own, prints the two process ids and holds on to the handle, so that
/// nothing but the end of `neoc` ends them. What follows it is how the script ends.
#[cfg(unix)]
const STARTS_A_PROCESS: &str = r#"local process = require("std:process")
local child = assert(process.spawn({ program = "sh", args = { "-c", "sleep 300 & echo $$ $!; wait" } }))
local ids = ""
while not string.find(ids, "\n", 1, true) do
    ids = ids .. assert(child:read())
end
print("ids " .. ids)
kept = child
"#;

/// Whether the process `id` still runs. One that ended and that nobody has reaped yet (a zombie) does not.
#[cfg(unix)]
fn runs(id: &str) -> bool {
    let out = Command::new("ps")
        .args(["-o", "stat=", "-p", id])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&out.stdout);
    let state = state.trim();
    !state.is_empty() && !state.starts_with('Z')
}

/// Run `neoc run` on a script that starts a process and then ends as `ending` says, and check that the process and
/// the one it started are gone with it.
#[cfg(unix)]
fn assert_no_process_outlives(name: &str, ending: &str, exit_code: i32) {
    let dir = tempdir().unwrap();
    let script = write(dir.path(), name, &format!("{STARTS_A_PROCESS}{ending}\n"));
    let out = Command::new(BIN)
        .args(["run", "--allow", "std:process,lib:test"])
        .arg(&script)
        .env("NEOC_TEST_TIMEOUT_SECS", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(exit_code), "{name}: {stdout}");
    let ids: Vec<&str> = stdout
        .lines()
        .find_map(|line| line.strip_prefix("ids "))
        .unwrap_or_else(|| panic!("{name}: the script did not print the ids: {stdout}"))
        .split_whitespace()
        .collect();
    assert_eq!(ids.len(), 2, "{name}: {stdout}");
    // the kill was sent before `neoc` ended; the processes are gone a moment after it
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while ids.iter().any(|id| runs(id)) {
        assert!(
            std::time::Instant::now() < deadline,
            "{name}: a process outlived the script (ids {ids:?})"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// NEOC-366: `neoc run` ends by `exit` when a script fails, which runs no destructor. A process the script started
/// must not live on, however the run ends.
#[cfg(unix)]
#[test]
fn a_process_a_script_started_does_not_outlive_the_run() {
    assert_no_process_outlives("ends.lua", "", 0);
    assert_no_process_outlives("raises.lua", "error(\"boom\")", 1);
    assert_no_process_outlives(
        "fails.test.lua",
        "local t = require(\"lib:test\")\nt.test(\"fails\", function() t.expect(1):toBe(2) end)",
        1,
    );
    assert_no_process_outlives(
        "hangs.test.lua",
        "local t = require(\"lib:test\")\nt.test(\"spins\", function() while true do end end)",
        124,
    );
}

/// Waits in Luau for the shell that `@lute/process` started to write its id to the file `_NEOC_ARGS[1]`, and gives it.
// Used only by the Unix process tests below; unused on Windows, where `-D warnings` refuses dead code.
#[cfg(unix)]
const WAITS_FOR_THE_PID: &str = r#"local fs = require("std:fs")
local task = require("std:task")
local file = _NEOC_ARGS[1]
local function started()
    for _ = 1, 1000 do
        local text = fs.read(file)
        if text and string.find(tostring(text), "\n", 1, true) then
            return string.match(tostring(text), "%d+")
        end
        task.wait(0.01)
    end
    error("the process never started")
end
"#;

/// Story 030 (and 024's sixth criterion): a process `@lute/process` started does not outlive the worker that waits
/// for it, when the worker is terminated, nor a run that fails while it runs.
#[cfg(unix)]
#[test]
fn a_process_lutes_run_started_does_not_outlive_its_worker_or_the_run() {
    let dir = tempdir().unwrap();
    let pid_file = dir.path().join("pid");
    let worker = write(
        dir.path(),
        "worker.luau",
        &format!(
            "{WAITS_FOR_THE_PID}{}",
            r#"local process = require("@lute/process")
local thread = require("std:thread")
local worker = assert(thread.spawn(`require("@lute/process").system("echo $$ > '{file}'; exec sleep 300", \{ system = "/bin/sh" })`))
local pid = started()
worker:terminate()
for _ = 1, 500 do
    if not process.run({ "kill", "-0", pid }).ok then
        print("gone")
        return
    end
    task.wait(0.01)
end
error("the process outlived its worker: " .. pid)
"#
        ),
    );
    let out = Command::new(BIN)
        .args(["run", "-A"])
        .arg(&worker)
        .arg("--")
        .arg(&pid_file)
        .output()
        .unwrap();
    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).trim()
        ),
        (Some(0), "gone"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let _ = fs::remove_file(&pid_file);
    let fails = write(
        dir.path(),
        "fails.luau",
        &format!(
            "{WAITS_FOR_THE_PID}{}",
            r#"task.spawn(function()
    require("@lute/process").system(`echo $$ > '{file}'; exec sleep 300`, { system = "/bin/sh" })
end)
print("pid " .. started())
error("boom")
"#
        ),
    );
    let out = Command::new(BIN)
        .args(["run", "-A"])
        .arg(&fails)
        .arg("--")
        .arg(&pid_file)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    let pid = stdout
        .lines()
        .find_map(|line| line.strip_prefix("pid "))
        .unwrap_or_else(|| panic!("the script did not print the id: {stdout}"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while runs(pid) {
        assert!(
            std::time::Instant::now() < deadline,
            "the process outlived the run ({pid})"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Every module the runtime declares (`#[mlua_ir::module("<name>")]` in the source of `neoc-vm-std` and `neoc-vm-lib-*`)
/// is in the built binary. A module registers itself when its object code is linked, so a module the
/// linker dropped would be missing from `require` with nothing else to say so. The names are read from the source,
/// not from the registry of this test binary, which the same linker built.
#[test]
fn the_binary_links_every_module_of_the_runtime() {
    fn declared(dir: &Path, names: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                declared(&path, names);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let source = fs::read_to_string(&path).unwrap();
                // the attribute itself, at the start of a line: a doc comment that shows one is not a module
                for line in source.lines() {
                    if let Some(rest) = line.strip_prefix("#[mlua_ir::module(\"") {
                        names.push(rest.split('"').next().unwrap().to_owned());
                    }
                }
            }
        }
    }
    let mut names = Vec::new();
    // the modules of `neoc-vm-std` and of the `neoc-vm-lib-*` crates
    for dir in ["../neoc-vm-std/src", "../neoc-vm-lib"] {
        declared(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir), &mut names);
    }
    names.sort();
    assert!(
        names.len() > 40 && names.iter().any(|n| n == "lib:http"),
        "{names:?}"
    );

    let dir = tempdir().unwrap();
    let list = names
        .iter()
        .map(|n| format!("{n:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    let src = write(
        dir.path(),
        "all.lua",
        &format!(
            "for _, name in {{ {list} }} do assert(type(require(name)) == \"table\", name) end\nprint(\"all\")\n"
        ),
    );
    let out = Command::new(BIN)
        .args(["run", "-A"])
        .arg(&src)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "all");
}

/// `@lute/process`'s `exit` reads its code as Lute's `luaL_optinteger` does: a number is truncated toward zero and a
/// numeric string is read as a number, so a Lute script that exits with a computed value ends the same way on neoc.
#[test]
fn lute_process_exit_truncates_its_code_as_lute_does() {
    for (code, expected) in [("1.5", 1), (r#""3.5""#, 3), ("nil", 0), ("2.9", 2)] {
        let out = Command::new(BIN)
            .args(["run", "--allow", "@lute/process", "-e"])
            .arg(format!(r#"require("@lute/process").exit({code})"#))
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.is_empty(), "exit({code}): {stderr}");
        assert_eq!(out.status.code(), Some(expected), "exit({code})");
    }
}

// --- permissions: a script loads only the modules it was allowed ---

const LOADS_JSON: &str = "local x = 1\nlocal json = require(\"lib:json\")\nprint(\"loaded\")\n";

fn neoc(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn an_ungranted_module_is_denied_without_a_terminal_with_the_call_site_and_the_fixes() {
    let dir = tempdir().unwrap();
    write(dir.path(), "load.lua", LOADS_JSON);
    let out = neoc(dir.path(), &["run", "load.lua"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("permission denied for module \"lib:json\""),
        "{stderr}"
    );
    assert!(
        stderr.contains("load.lua:2") && stderr.contains("require(\"lib:json\")"),
        "{stderr}"
    );
    assert!(
        stderr.contains("neoc.json") && stderr.contains("--allow") && stderr.contains("-A"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("neoc.json").exists(),
        "denial writes nothing"
    );
}

#[test]
fn eval_is_denied_at_its_own_call_site() {
    let dir = tempdir().unwrap();
    let out = neoc(
        dir.path(),
        &["run", "-e", "local j = require(\"lib:json\")"],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("<eval>:1"));
    assert!(
        neoc(
            dir.path(),
            &["run", "--allow", "lib:json", "-e", "require(\"lib:json\")"]
        )
        .status
        .success()
    );
}

#[test]
fn allow_flags_allow_repeated_and_comma_separated() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "load.lua",
        "require(\"lib:json\") require(\"lib:hex\") print(\"ok\")",
    );
    let out = neoc(
        dir.path(),
        &[
            "run", "--allow", "lib:hex", "--allow", "lib:json", "load.lua",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        neoc(
            dir.path(),
            &["run", "--allow", "lib:hex,lib:json", "load.lua"]
        )
        .status
        .success()
    );
    assert_eq!(
        neoc(dir.path(), &["run", "--allow", "lib:hex", "load.lua"])
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn allow_all_allows_everything() {
    let dir = tempdir().unwrap();
    write(dir.path(), "load.lua", LOADS_JSON);
    assert!(
        neoc(dir.path(), &["run", "-A", "load.lua"])
            .status
            .success()
    );
    assert!(
        neoc(dir.path(), &["run", "--allow-all", "load.lua"])
            .status
            .success()
    );
}

#[test]
fn a_config_found_above_the_working_directory_allows_its_modules() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "neoc.json",
        r#"{ "name": "x", "allow": ["lib:json"] }"#,
    );
    write(dir.path(), "load.lua", LOADS_JSON);
    let nested = dir.path().join("a/b");
    fs::create_dir_all(&nested).unwrap();
    let out = neoc(&nested, &["run", "../../load.lua"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_malformed_config_names_the_file() {
    let dir = tempdir().unwrap();
    write(dir.path(), "neoc.json", "{ nope");
    write(dir.path(), "load.lua", LOADS_JSON);
    let out = neoc(dir.path(), &["run", "load.lua"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("neoc.json") && stderr.contains("not valid JSON"),
        "{stderr}"
    );
}

#[test]
fn an_unknown_module_in_a_flag_or_the_config_lists_the_close_ones() {
    let dir = tempdir().unwrap();
    write(dir.path(), "load.lua", LOADS_JSON);
    let out = neoc(dir.path(), &["run", "--allow", "lib:jsn", "load.lua"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unknown module \"lib:jsn\" in --allow"),
        "{stderr}"
    );
    assert!(stderr.contains("lib:json"), "{stderr}");
    write(dir.path(), "neoc.json", r#"{ "allow": ["lib:jsn"] }"#);
    let out = neoc(dir.path(), &["run", "load.lua"]);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("in "),
        "config named as the origin"
    );
}

/// A compiled script that is not a bundle (`lib:compile`'s) reports a refused module as `neoc run` does: the call
/// site and the module, not a bare runtime error.
#[test]
fn a_compiled_script_reports_a_refused_module_with_its_call_site() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "main.lua",
        "local x = 1\nrequire(\"lib:hex\")\n",
    );
    write(
        dir.path(),
        "build.lua",
        "assert(require(\"lib:compile\").bundle({ entrypoint = \"main.lua\", output = \"app\" }))\n",
    );
    let build = neoc(
        dir.path(),
        &["run", "--allow", "lib:compile,lib:json", "build.lua"],
    );
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let out = Command::new(dir.path().join("app"))
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("permission denied for module \"lib:hex\""),
        "{stderr}"
    );
    assert!(stderr.contains("require(\"lib:hex\")"), "{stderr}");
}

#[test]
fn a_compiled_executable_carries_its_allowlist_and_never_asks() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "main.lua",
        "print(pcall(require, \"lib:json\"))\nprint(pcall(require, \"lib:hex\"))\n",
    );
    write(
        dir.path(),
        "build.lua",
        "assert(require(\"lib:compile\").bundle({ entrypoint = \"main.lua\", output = \"app\" }))\n",
    );
    let build = neoc(
        dir.path(),
        &["run", "--allow", "lib:compile,lib:json", "build.lua"],
    );
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let out = Command::new(dir.path().join("app"))
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut lines = stdout.lines();
    assert!(lines.next().unwrap().starts_with("true"), "{stdout}");
    let denied = lines.next().unwrap();
    assert!(
        denied.starts_with("false") && denied.contains("built without it"),
        "{stdout}"
    );
}

// --- the scheduler: what a run waits for, and what it lets go ---

/// Runs neoc with `args` in `dir`, its standard input a pipe whose writer this test holds open until the run is over,
/// and fails when the run has not ended within `secs` (it is killed first). What it printed.
fn run_within(dir: &Path, args: &[&str], secs: u64) -> std::process::Output {
    run_within_input(dir, args, secs, b"")
}

/// [`run_within`], with `input` written to the standard input as the run starts (the pipe stays open).
fn run_within_input(dir: &Path, args: &[&str], secs: u64, input: &[u8]) -> std::process::Output {
    use std::io::{Read as _, Write as _};
    let mut child = Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut held = child.stdin.take();
    if let Some(stdin) = held.as_mut().filter(|_| !input.is_empty()) {
        stdin.write_all(input).unwrap();
        stdin.flush().unwrap();
    }
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        bytes
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("neoc {args:?} did not end within {secs} s");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    drop(held);
    std::process::Output {
        status,
        stdout: out.join().unwrap(),
        stderr: err.join().unwrap(),
    }
}

/// Runs `script` (the file `main.luau` in a fresh folder) with `--allow allow`, within `secs`.
fn run_script_within(script: &str, allow: &str, secs: u64) -> std::process::Output {
    let dir = tempdir().unwrap();
    write(dir.path(), "main.luau", script);
    run_within(dir.path(), &["run", "--allow", allow, "main.luau"], secs)
}

fn stdout_of(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Story 024: an `@lute/io.read` given up (its coroutine closed) does not keep the program alive once the script is
/// done, though the input stays open (it once lasted until the input closed).
#[test]
fn a_read_of_standard_input_given_up_does_not_keep_the_run_alive() {
    let out = run_script_within(
        r#"local io = require("@lute/io")
local task = require("@lute/task")
local reader = task.spawn(function() io.read() print("never") end)
task.wait(0.05)
coroutine.close(reader)
print("done")
"#,
        "@lute/io,@lute/task",
        20,
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(stdout_of(&out).trim(), "done");
}

/// Story 024: a chunk of standard input read for an `@lute/io.read` whose coroutine is closed before it takes the
/// chunk goes to the next read (it was lost, and the next read waited for more input).
#[test]
fn a_chunk_read_for_a_read_given_up_goes_to_the_next_read() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "main.luau",
        r#"local io = require("@lute/io")
local task = require("@lute/task")
local reader = task.spawn(function() io.read() print("never") end)
-- the chunk arrives for `reader` while the main chunk holds the VM, before `reader` can take it
local started = os.clock()
while os.clock() - started < 0.5 do end
coroutine.close(reader)
io.write("next read: " .. io.read())
"#,
    );
    let out = run_within_input(
        dir.path(),
        &["run", "--allow", "@lute/io,@lute/task", "main.luau"],
        20,
        b"hello\n",
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(stdout_of(&out), "next read: hello\n");
}

/// Decision 025: writes of `@lute/io` from several threads reach the output in the order of the calls, as Lute's
/// stream queue has them.
#[test]
fn lute_io_writes_reach_the_output_in_the_order_of_the_calls() {
    let out = run_script_within(
        r#"local io = require("@lute/io")
local task = require("@lute/task")
for i = 1, 200 do
    task.spawn(function() io.write(tostring(i) .. "\n") end)
end
"#,
        "@lute/io,@lute/task",
        30,
    );
    assert!(out.status.success(), "{out:?}");
    let expected: Vec<String> = (1..=200).map(|i| i.to_string()).collect();
    assert_eq!(stdout_of(&out).lines().collect::<Vec<_>>(), expected);
}

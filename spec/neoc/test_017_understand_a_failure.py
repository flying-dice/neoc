"""Story 017: Understand a failure from its message."""

import pytest

from harness.runner import flat

STORY = ("neoc", "017")


def nonblank(text):
    return [l for l in text.splitlines() if l.strip()]


@pytest.mark.story(*STORY, ac=1)
def test_a_denied_module_shows_the_module_the_call_site_and_the_three_fixes(sandbox):
    """A denied module shows the module, the call site and the three fixes."""
    res = sandbox.script('local fs = require("@neoc/fs")')
    err = res.flat_stderr
    assert 'permission denied for module "@neoc/fs"' in err and "main.luau:1:12" in err
    assert 'Add "@neoc/fs" to "allow" in neoc.json, run with --allow @neoc/fs, or run with -A' in err


@pytest.mark.story(*STORY, ac=2)
def test_a_module_that_cannot_be_found_lists_everything_tried_in_loader_order(sandbox):
    """A module that cannot be found lists everything tried, in `package.loaders` order..."""
    res = sandbox.script('require("nothing_by_that_name")')
    err = res.stderr
    assert res.returncode == 1 and "module 'nothing_by_that_name' not found" in res.flat_stderr
    order = [err.find(t) for t in ("nothing_by_that_name.luau'", "nothing_by_that_name.lua'", "nothing_by_that_name/init.luau'",
                                   "nothing_by_that_name/init.lua'", "nothing_by_that_name.so'", "nothing_by_that_name.dylib'")]
    assert all(o >= 0 for o in order) and order == sorted(order), err
    assert "neoc::E0001" in err


@pytest.mark.story(*STORY, ac=2)
def test_a_name_that_looks_like_a_builtin_gets_the_closest_names(sandbox):
    """...and the closest built-in names when the name looks like one."""
    res = sandbox.script('require("@neoc/jsn")')
    assert res.returncode == 1 and 'did you mean "@neoc/json"' in res.flat_stderr, res
    assert "neoc::E0001" in res.stderr and "module '@neoc/jsn' not found" in res.flat_stderr, res
    res = sandbox.script('require("@neoc/fz")')
    assert res.returncode == 1 and 'did you mean "@neoc/fs"' in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.native
def test_an_abi_mismatch_names_both_strings_and_what_to_rebuild(sandbox, native_libs, neoc_abi):
    """An ABI mismatch names both strings and says what to rebuild."""
    sandbox.put_native(native_libs.stale)
    res = sandbox.script('print(select(2, pcall(require, "hello_native")))', "--allow", "hello_native")
    out = flat(res.stdout)
    assert "neoc-module/1 luau/1 mlua/0.0.0" in out and neoc_abi in out and "Rebuild it against the neoc-module crate" in out


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_a_library_not_built_yet_names_the_file_and_says_to_run_cargo_build_release_at_compile(sandbox):
    """A native library that is not built yet names the file it looked for and says to run `cargo build --release`."""
    sandbox.write("app/main.luau", 'require("hello_native")')
    sandbox.write("app/neoc.json", '{ "allow": ["hello_native"] }')
    res = sandbox.neoc("compile", "app")
    assert res.returncode == 1 and "hello_native.so" in res.flat_stderr and "cargo build --release" in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_a_library_not_built_yet_says_to_run_cargo_build_release_at_run_time_too(sandbox):
    """...(at run time as well as when compiling)."""
    res = sandbox.script('require("hello_native")', "--allow", "hello_native")
    assert res.returncode == 1 and "cargo build --release" in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.parametrize("content,what", [("{ nope", "not valid JSON"), ('{ "allow": "@neoc/json" }', '"allow" must be an array')])
def test_an_invalid_neoc_json_names_the_file_what_is_wrong_and_the_expected_shape(sandbox, content, what):
    """A `neoc.json` that is invalid names the file and what is wrong, and shows what the file should look like."""
    sandbox.write("neoc.json", content)
    res = sandbox.script('print(1)')
    err = res.flat_stderr
    assert res.returncode == 1 and "neoc.json" in err and what in err, res
    assert 'neoc.json is { "allow": ["@neoc/http", "@neoc/fs"] }' in err


@pytest.mark.story(*STORY, ac=6)
def test_an_unknown_module_in_a_flag_or_neoc_json_names_where_it_was_written(sandbox):
    """An unknown module in a flag or `neoc.json` names where it was written and lists the closest names."""
    flag = sandbox.script('print(1)', "--allow", "@neoc/fz")
    assert "in --allow" in flag.flat_stderr and 'did you mean "@neoc/fs"' in flag.flat_stderr, flag
    sandbox.write("neoc.json", '{ "allow": ["@neoc/fz"] }')
    cfg = sandbox.run("main.luau")
    assert "neoc.json" in cfg.flat_stderr and 'did you mean "@neoc/fs"' in cfg.flat_stderr, cfg
    assert "neoc::E0005" in flag.stderr and "neoc::E0005" in cfg.stderr


@pytest.mark.story(*STORY, ac=7)
def test_an_archive_over_a_limit_names_the_limit(sandbox):
    """An archive over a limit names the limit."""
    target = sandbox.make_zip("many.zip", dict({"main.luau": "print(1)"}, **{"f%d.txt" % i: "x" for i in range(2001)}))
    res = sandbox.run(target)
    assert res.returncode == 1 and "more than 2000 entries" in res.flat_stderr, res
    res = sandbox.run(sandbox.make_zip("long.zip", {"main.luau": "print(1)", "a" * 241 + ".luau": "x"}))
    assert "path over 240 characters" in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=8)
def test_a_runtime_error_in_a_script_shows_the_file_and_line(sandbox):
    """A runtime error in a script shows the file and line."""
    res = sandbox.script('local x = 1\n\nerror("boom")')
    assert res.returncode == 1 and "main.luau" in res.stderr and ":3:" in res.stderr and "boom" in res.stderr, res
    res = sandbox.script('local t = nil\nprint(t.field)')
    assert ":2:" in res.stderr and "main.luau" in res.stderr


@pytest.mark.story(*STORY, ac=9)
@pytest.mark.parametrize("args", [["run", "nothere.luau"], ["bundle", "nothere.luau", "-o", "o.luau"], ["init", "p"],
                                  ["compile", "nowhere"]],
                         ids=["run-missing-script", "bundle-missing-entry", "init-without-kind", "compile-missing-folder"])
def test_a_failure_of_the_command_line_itself_is_one_line_starting_error(sandbox, args):
    """A failure of the command line itself (not of a script) is one line starting `error:`."""
    res = sandbox.neoc(*args)
    assert res.returncode == 1, res
    lines = nonblank(res.stderr)
    assert len(lines) == 1 and lines[0].startswith("error: "), res


@pytest.mark.story(*STORY, ac=10)
def test_module_permission_and_configuration_failures_carry_stable_codes(sandbox):
    """Module, permission, configuration and payload failures carry a stable code (`neoc::E0001` module not found, `E0002` corrupt payload, `E0004` permission denied, `E0005` unknown allowed module, `E0006` configuration)."""
    assert "neoc::E0001" in sandbox.script('require("nothing_here")').stderr
    assert "neoc::E0004" in sandbox.script('require("@neoc/fs")').stderr
    assert "neoc::E0005" in sandbox.script('print(1)', "--allow", "@neoc/fz").stderr
    sandbox.write("neoc.json", "{ bad")
    assert "neoc::E0006" in sandbox.run("main.luau").stderr
    sandbox.path("neoc.json").unlink()
    # a payload whose trailer is damaged
    sandbox.write("app/main.luau", 'print("hi")')
    assert sandbox.neoc("compile", "app").returncode == 0
    data = (sandbox.work / "app" / "app").read_bytes()
    broken = sandbox.root / "broken"
    broken.write_bytes(data[:-4] + b"\x00\x00\x00\x00")
    broken.chmod(0o755)
    res = sandbox.neoc(exe=broken, cwd=sandbox.root)
    assert res.returncode == 1 and "neoc::E0002" in res.stderr and "payload corrupt" in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=10)
def test_e0003_engine_start_up(sandbox):
    """`E0003` engine start-up."""
    pytest.skip("an engine start-up failure cannot be provoked from outside the process (no input makes the engine fail to start)")

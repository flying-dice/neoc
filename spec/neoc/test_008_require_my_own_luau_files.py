"""Story 008: Require my own Luau files."""
import pytest

STORY = ("neoc", "008")

PRINT_GREET = 'print(require("greet"))'


@pytest.mark.story(*STORY, ac=1)
def test_require_tries_luau_lua_init_luau_init_lua_in_that_order(sandbox):
    """With the default `package.path`, `require("greet")` loads `./greet.luau`, then `./greet.lua`, `./greet/init.luau`, `./greet/init.lua`, in that order."""
    candidates = ["greet.luau", "greet.lua", "greet/init.luau", "greet/init.lua"]
    for rel in candidates:
        sandbox.write(rel, 'return "%s"' % rel)
    sandbox.write("main.luau", PRINT_GREET)
    for rel in candidates:
        res = sandbox.run("main.luau")
        assert res.returncode == 0 and res.stdout.strip() == rel, res
        sandbox.path(rel).unlink()


@pytest.mark.story(*STORY, ac=2)
def test_the_root_is_the_working_directory_not_the_scripts_folder(sandbox):
    """`./` is the working directory (for a script run from a path), not the script's folder; a file requires its neighbours by name from that root."""
    sandbox.write("sub/main.luau", 'print("bare", (pcall(require, "neighbour")))\nprint(require("sub.neighbour"))')
    sandbox.write("sub/neighbour.luau", 'return "found"')
    res = sandbox.run("sub/main.luau")
    assert res.returncode == 0, res
    assert res.stdout.splitlines() == ["bare\tfalse", "found"], res
    # run from the folder itself and the bare name is found
    sandbox.write("sub/inside.luau", 'print(require("neighbour"))')
    inside = sandbox.run("inside.luau", cwd=sandbox.work / "sub")
    assert inside.returncode == 0 and inside.stdout.strip() == "found", inside


@pytest.mark.story(*STORY, ac=3)
def test_a_dotted_name_is_a_folder_path(sandbox):
    """`require("a.b")` loads `a/b.luau`: the dot is the directory separator."""
    sandbox.write("a/b.luau", 'return "a/b.luau"')
    sandbox.write("a/c/d.luau", 'return "a/c/d.luau"')
    res = sandbox.script('print(require("a.b"))\nprint(require("a.c.d"))')
    assert res.stdout.split() == ["a/b.luau", "a/c/d.luau"], res


@pytest.mark.story(*STORY, ac=4)
def test_a_file_runs_once_and_later_requires_return_the_same_value(sandbox):
    """A file runs once; a second `require` returns the same value from `package.loaded`."""
    sandbox.write("once.luau", 'print("running once")\nreturn { n = 1 }')
    res = sandbox.script('local a = require("once")\nlocal b = require("once")\nprint(a == b, package.loaded.once == a)')
    assert res.stdout.splitlines() == ["running once", "true\ttrue"], res


@pytest.mark.story(*STORY, ac=5)
def test_a_module_that_returns_nothing_is_stored_as_true(sandbox):
    """A module that returns nothing is stored in `package.loaded` as `true`."""
    sandbox.write("quiet.luau", 'local x = 1')
    res = sandbox.script('print(require("quiet"), package.loaded.quiet)')
    assert res.stdout.strip() == "true\ttrue", res


@pytest.mark.story(*STORY, ac=6)
def test_a_require_cycle_is_an_error(sandbox):
    """A require cycle is an error that contains `loop or previous error loading module`."""
    sandbox.write("one.luau", 'require("two")')
    sandbox.write("two.luau", 'require("one")')
    res = sandbox.script('require("one")')
    assert res.returncode == 1 and "loop or previous error loading module" in res.output, res


@pytest.mark.story(*STORY, ac=7)
def test_a_name_with_a_slash_backslash_or_colon_is_never_looked_up_as_a_file(sandbox):
    """A name that contains `/`, `\\` or `:` is never looked up as a file or library; `require("../x")` says `'../x' is a path, not a module name: use dots for folders`."""
    sandbox.write("a/b.luau", 'return "a/b"')
    sandbox.write("x.luau", 'return "x"')
    sandbox.write("foo:bar.luau", 'return "colon file"')
    res = sandbox.script(
        'for _, n in ipairs({"../x", "a/b", "a\\\\b", "foo:bar"}) do\n'
        '  local ok, err = pcall(require, n)\n  print(ok, (string.gsub(tostring(err), "\\n.*", "")))\n  print(err)\nend')
    assert res.returncode == 0, res
    assert "true" not in [line.split("\t")[0] for line in res.stdout.splitlines() if "\t" in line]
    assert "'../x' is a path, not a module name: use dots for folders" in res.stdout
    assert "colon file" not in res.stdout


@pytest.mark.story(*STORY, ac=8)
def test_a_local_luau_file_loads_with_no_prompt_and_no_allow(sandbox):
    """A local Luau file loads with no prompt and no entry in `allow`..."""
    sandbox.write("local_mod.luau", 'return "local"')
    res = sandbox.script('print(require("local_mod"))', "--no-prompt")
    assert res.returncode == 0 and res.stdout.strip() == "local", res


@pytest.mark.story(*STORY, ac=8)
def test_what_a_local_file_requires_is_still_checked(sandbox):
    """...what it requires itself is still checked against the allowed modules."""
    sandbox.write("local_mod.luau", 'local fs = require("std:fs")\nreturn "local"')
    res = sandbox.script('print(require("local_mod"))')
    assert res.returncode == 1 and 'permission denied for module "std:fs"' in res.stderr, res
    ok = sandbox.run("main.luau", "--allow", "std:fs")
    assert ok.returncode == 0 and ok.stdout.strip() == "local", ok


@pytest.mark.story(*STORY, ac=9)
def test_a_missing_module_lists_each_place_tried(sandbox):
    """When no loader finds a module, the error lists each place tried (the preload entry, each `package.path` file, each `package.cpath` file)."""
    res = sandbox.script('print(select(2, pcall(require, "nothing_here")))')
    out = res.stdout
    expected = ["no field package.preload['nothing_here']", "no file './nothing_here.luau'", "no file './nothing_here.lua'",
                "no file './nothing_here/init.luau'", "no file './nothing_here/init.lua'", "no file './nothing_here.so'",
                "no file './nothing_here.dylib'"]
    positions = [out.find(item) for item in expected]
    assert all(p >= 0 for p in positions), out
    assert positions == sorted(positions), "listed in loader order: " + out
    custom = sandbox.script('package.path = "./one/?.luau;./two/?.luau"\npackage.cpath = "./c/?.so"\n'
                            'print(select(2, pcall(require, "zzz")))')
    for item in ("no file './one/zzz.luau'", "no file './two/zzz.luau'", "no file './c/zzz.so'"):
        assert item in custom.stdout, custom


@pytest.mark.story(*STORY, ac=10)
def test_a_faulty_module_names_the_module_and_its_file_and_is_not_remembered(sandbox):
    """A module with a syntax or run-time fault names the module and its file, and a failed module is not remembered as loaded."""
    sandbox.write("broken_syntax.luau", 'local x = = 1')
    sandbox.write("broken_run.luau", 'error("boom")')
    res = sandbox.script(
        'local ok1, e1 = pcall(require, "broken_syntax")\nprint(e1)\n'
        'local ok2, e2 = pcall(require, "broken_run")\nprint(e2)\n'
        'print("loaded:", package.loaded.broken_syntax, package.loaded.broken_run)\n'
        'local again = pcall(require, "broken_run")\nprint("again", again)')
    out = res.stdout
    assert "broken_syntax" in out and "./broken_syntax.luau" in out
    assert "broken_run" in out and "boom" in out
    assert "loaded:\tnil\tnil" in out and "again\tfalse" in out  # asked again: it ran (and failed) again

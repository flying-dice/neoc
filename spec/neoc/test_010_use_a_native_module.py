"""Story 010: Use a native module."""
import os

import pytest

from harness import native as nat
from harness.runner import answer_prompt, finish, flat

STORY = ("neoc", "010")
EXT = nat.EXT


def install_cargo_output(sandbox, libs):
    """Where cargo leaves a library: ./target/release/lib<name>.<ext>, with no copy step."""
    target = sandbox.work / "target" / "release"
    target.mkdir(parents=True)
    import shutil
    shutil.copy(str(libs.good), str(target / libs.filename))


@pytest.mark.story(*STORY, ac=1)
@pytest.mark.native
def test_require_opens_cargos_own_output_through_package_cpath(sandbox, native_libs):
    """With `package.cpath = "./target/release/lib?.dylib;./target/release/lib?.so;" .. package.cpath`, `require("my_lib")` opens `libmy_lib` from cargo's own output folder with no copy step."""
    install_cargo_output(sandbox, native_libs)
    res = sandbox.script('package.cpath = "./target/release/lib?.dylib;./target/release/lib?.so;" .. package.cpath\n'
                         'local m = require("hello_native")\nprint(m.greet("neoc"), m.add(2, 3))', "--allow", "hello_native")
    assert res.returncode == 0 and res.stdout.strip() == "hello, neoc\t5", res


@pytest.mark.story(*STORY, ac=2)
@pytest.mark.native
def test_require_a_dot_b_calls_luaopen_a_b_and_a_hyphen_drops_the_prefix(sandbox, native_libs, multi_library):
    """`require("a.b")` calls the entry `luaopen_a_b`; a hyphen in the name drops everything up to and including the first hyphen (`a.v1-b.c` calls `luaopen_b_c`)."""
    import shutil
    for rel in ("a/b", "a/v1-b/c"):
        target = sandbox.work / ("%s.%s" % (rel, EXT))
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(str(multi_library), str(target))
    res = sandbox.script('print(require("a.b"))\nprint(require("a.v1-b.c"))', "--allow", "a.b,a.v1-b.c")
    assert res.returncode == 0 and res.stdout.split() == ["a_b", "b_c"], res


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.native
def test_the_all_in_one_loader_opens_the_roots_library_and_asks_for_the_whole_name(sandbox, native_libs, multi_library):
    """The all-in-one loader opens the library of the name's root (`a` for `a.b`) and calls `luaopen_a_b`; the permission for it is asked for the whole name (`a.b`)."""
    sandbox.put_native(multi_library, name="a")  # ./a.<ext> holds luaopen_a_b; there is no a/b.<ext>
    sandbox.write("main.luau", 'print(require("a.b"))')
    denied = sandbox.run("main.luau", "--allow", "a")  # the root's name is not the name asked for
    assert denied.returncode == 1 and 'permission denied for module "a.b"' in denied.output, denied
    child = sandbox.spawn("run", "main.luau")
    prompt = answer_prompt(child, "o")
    text, status = finish(child)
    assert "native module a.b" in flat(prompt)
    assert status == 0 and "a_b" in text
    ok = sandbox.run("main.luau", "--allow", "a.b")
    assert ok.returncode == 0 and ok.stdout.strip() == "a_b", ok


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_loadlib_opens_an_entry_directly_and_star_only_links(sandbox, native_libs):
    """`package.loadlib(path, "luaopen_x")` opens one directly; `"*"` only links the library."""
    sandbox.put_native(native_libs.good)
    res = sandbox.script(
        'local lib = "./hello_native.%s"\n'
        'local f = package.loadlib(lib, "luaopen_hello_native")\nprint(type(f), f().add(4, 5))\n'
        'print(package.loadlib(lib, "*"))\n'
        'local nf, msg, where = package.loadlib(lib, "luaopen_nothing_here")\nprint(nf, where)' % EXT, "--allow", "hello_native")
    assert res.returncode == 0, res
    assert res.stdout.splitlines() == ["function\t9", "true", "nil\tinit"], res


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.native
@pytest.mark.parametrize("how", ["flag", "neoc.json"])
def test_a_native_library_is_allowed_by_bare_name(sandbox, native_libs, how):
    """A native library is allowed by its bare name (`--allow my_lib`, `"allow": ["my_lib"]`, or allow always at the prompt)..."""
    sandbox.put_native(native_libs.good)
    sandbox.write("main.luau", 'print(require("hello_native").add(1, 1))')
    if how == "flag":
        res = sandbox.run("main.luau", "--allow", "hello_native")
    else:
        sandbox.write("neoc.json", '{ "allow": ["hello_native"] }')
        res = sandbox.run("main.luau")
    assert res.returncode == 0 and res.stdout.strip() == "2", res


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.native
def test_allow_always_at_the_native_prompt_records_the_bare_name(sandbox, native_libs):
    """...or allow always at the prompt), and the prompt reads `native module my_lib (my_lib.dylib)`, the file as `package.cpath` named it with any leading `./` dropped."""
    sandbox.put_native(native_libs.good)
    sandbox.write("main.luau", 'print(require("hello_native").add(1, 1))')
    child = sandbox.spawn("run", "main.luau")
    prompt = answer_prompt(child, "a")
    text, status = finish(child)
    assert "neoc wants to load native module hello_native (hello_native.%s)" % EXT in flat(prompt)
    assert status == 0
    import json
    assert json.loads(sandbox.read("neoc.json")) == {"allow": ["hello_native"]}
    assert sandbox.run("main.luau").returncode == 0
    # a path as package.cpath names it keeps its folders: only the leading ./ goes
    install_cargo_output(sandbox, native_libs)
    sandbox.write("neoc.json", '{ "allow": [] }')
    sandbox.write("deep.luau", 'package.cpath = "./target/release/lib?.%s"\nrequire("hello_native")' % EXT)
    child = sandbox.spawn("run", "deep.luau")
    prompt = answer_prompt(child, "n")
    finish(child)
    assert "(target/release/libhello_native.%s)" % EXT in flat(prompt)


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.native
def test_permission_is_asked_before_the_library_is_opened_for_require_and_loadlib(sandbox, ctor_library):
    """The permission is asked as the library is about to load, for `loadlib` too, under the same name as for `require`."""
    import shutil
    shutil.copy(str(ctor_library), str(sandbox.work / ("ctor_lib.%s" % EXT)))
    mark = sandbox.root / "mark"
    env = {"NEOC_SPEC_MARK": str(mark)}
    req = sandbox.script('print(pcall(require, "ctor_lib"))', env=env)
    assert "permission denied" in req.output and not mark.exists(), req  # asked first, opened never
    lib = sandbox.script('print(pcall(package.loadlib, "./ctor_lib.%s", "*"))' % EXT, env=env)
    assert "permission denied" in lib.output and not mark.exists(), lib
    # allowed under its bare name (the same for both), the file is read next: it is no neoc module, so it is never opened
    allowed = sandbox.script('print(package.loadlib("./ctor_lib.%s", "*"))' % EXT, "--allow", "ctor_lib", env=env)
    assert "is not a neoc module" in flat(allowed.output) and not mark.exists(), allowed


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.native
def test_loadlib_asks_under_the_same_name_as_require(sandbox, native_libs):
    """...for `loadlib` too, under the same name as for `require` (`--allow my_lib` covers `loadlib("libmy_lib.dylib")`)."""
    import shutil
    shutil.copy(str(native_libs.good), str(sandbox.work / native_libs.filename))
    res = sandbox.script('print(package.loadlib("./%s", "luaopen_hello_native"))' % native_libs.filename, "--allow", "hello_native")
    assert res.returncode == 0, res


@pytest.mark.story(*STORY, ac=7)
@pytest.mark.native
def test_a_rust_panic_is_a_lua_error_not_an_abort(sandbox, native_libs, panic_library):
    """The library's functions are ordinary mlua functions; a Rust panic is raised as a Lua error, not an abort."""
    sandbox.put_native(panic_library)
    res = sandbox.script('local m = require("hello_native")\nprint(m.add(1, 2))\n'
                         'local ok, err = pcall(m.boom)\nprint(ok, (string.find(tostring(err), "kaboom", 1, true)) ~= nil)\n'
                         'print("still running")', "--allow", "hello_native")
    assert res.returncode == 0, res
    assert res.stdout.splitlines() == ["3", "false\ttrue", "still running"], res

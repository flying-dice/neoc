"""Story 001: Run a script with only the modules it was allowed."""
import pytest

from harness.runner import PROMPT_END, finish

STORY = ("neoc", "001")

REMOVED = ["load", "loadstring", "dofile", "loadfile", "getfenv", "setfenv", "newproxy", "module", "collectgarbage",
           "gcinfo", "io", "os", "debug", "utf8", "vector", "integer"]


@pytest.mark.story(*STORY, ac=1)
def test_a_script_with_no_require_runs_with_no_permission_and_no_prompt(sandbox):
    """A script that uses only Luau and no `require` runs with no permission and no prompt."""
    sandbox.write("main.luau", 'local t = {} for i = 1, 3 do t[#t + 1] = i * 2 end print(table.concat(t, ","))')
    plain = sandbox.run("main.luau")
    assert (plain.returncode, plain.stdout.strip()) == (0, "2,4,6"), plain
    # also at a terminal: it never stops to ask
    child = sandbox.spawn("run", "main.luau")
    text, status = finish(child)
    assert PROMPT_END not in text and "2,4,6" in text and status == 0


@pytest.mark.story(*STORY, ac=2)
def test_unallowed_std_fs_cannot_read_or_write_a_file_until_allowed(sandbox):
    """A script that requires `std:fs` without it being allowed cannot read or write a file until the module is allowed."""
    sandbox.write("main.luau", 'local fs = require("std:fs")\nfs.write("made.txt", "hi")\nprint((fs.read("made.txt")))')
    denied = sandbox.run("main.luau")
    assert denied.returncode == 1 and "permission denied" in denied.output, denied
    assert not (sandbox.work / "made.txt").exists()
    allowed = sandbox.run("main.luau", "--allow", "std:fs")
    assert allowed.returncode == 0 and allowed.stdout.strip() == "hi", allowed
    assert (sandbox.work / "made.txt").read_text() == "hi"


@pytest.mark.story(*STORY, ac=3)
def test_globals_that_bypass_the_module_system_are_absent(sandbox):
    """The globals that would bypass the module system are absent (`load`, `loadstring`, `dofile`, ... `string.dump`, `coroutine.close`, ...)."""
    names = ", ".join('"%s"' % n for n in REMOVED)
    res = sandbox.script(
        'local present = {}\n'
        'for _, n in ipairs({%s}) do if _G[n] ~= nil then present[#present + 1] = n end end\n'
        'if string.dump ~= nil then present[#present + 1] = "string.dump" end\n'
        'if coroutine.close ~= nil then present[#present + 1] = "coroutine.close" end\n'
        'print("present:" .. table.concat(present, ","))\n'
        'local kept = {}\n'
        'for _, n in ipairs({"coroutine", "table", "string", "math", "bit32", "buffer", "require", "package", "print", "pcall"}) do\n'
        '  if _G[n] == nil then kept[#kept + 1] = n end end\n'
        'print("missing:" .. table.concat(kept, ","))' % names)
    assert res.returncode == 0, res
    assert res.stdout.splitlines() == ["present:", "missing:"], res


@pytest.mark.story(*STORY, ac=4)
def test_permission_is_per_module(sandbox):
    """Permission is per module: allowing `lib:http` does not allow `lib:json`."""
    sandbox.write("main.luau", 'require("lib:http")\nprint("http ok")\nrequire("lib:json")\nprint("json ok")')
    res = sandbox.run("main.luau", "--allow", "lib:http")
    assert res.returncode == 1 and "http ok" in res.stdout and "json ok" not in res.stdout, res
    assert 'permission denied for module "lib:json"' in res.stderr


@pytest.mark.story(*STORY, ac=5)
def test_permission_is_decided_at_the_first_require_not_at_a_lookup(sandbox):
    """The first `require` of an unallowed module is the moment permission is decided; looking a name up without loading it asks nothing."""
    res = sandbox.script(
        'print(package.preload["std:fs"] ~= nil)\n'
        'print(package.loaded["std:fs"])\n'
        'print("before")\n'
        'require("std:fs")\n'
        'print("after")')
    assert res.stdout.splitlines() == ["true", "nil", "before"], res
    assert res.returncode == 1 and "permission denied" in res.stderr


@pytest.mark.story(*STORY, ac=6)
def test_an_allowed_module_loads_without_further_check_however_often(sandbox):
    """A module that is allowed loads for the run without any further check, however often it is required."""
    res = sandbox.script(
        'local first = require("std:fs")\n'
        'for i = 1, 50 do assert(require("std:fs") == first) end\n'
        'local function again() return require("std:fs") end\n'
        'assert(again() == first)\n'
        'print("same")', "--allow", "std:fs", "--no-prompt")
    assert res.returncode == 0 and res.stdout.strip() == "same", res

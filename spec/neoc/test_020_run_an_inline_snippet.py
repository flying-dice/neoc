"""Story 020: Run an inline snippet."""
import pytest

from harness.runner import answer_prompt, finish, flat

STORY = ("neoc", "020")


@pytest.mark.story(*STORY, ac=1)
@pytest.mark.parametrize("flag", ["-e", "--eval"])
def test_eval_runs_the_snippet_and_prints(sandbox, flag):
    """`neoc run -e 'print(1 + 2)'` (or `--eval`) runs the snippet and prints `3`."""
    res = sandbox.neoc("run", flag, "print(1 + 2)")
    assert res.returncode == 0 and res.stdout.strip() == "3", res


@pytest.mark.story(*STORY, ac=2)
def test_eval_stands_where_a_script_would(sandbox):
    """There is one source of program text: `-e <source>` stands where a script would, so every argument after the source is the snippet's, a script path included (`neoc run -e 'print(...)' a.luau` hands the snippet `a.luau`), and an `-e` after a script is the script's argument ([decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md))."""
    sandbox.write("a.luau", 'print("script", table.concat(_NEOC_ARGS, "|"))')
    res = sandbox.eval('print(table.concat(_NEOC_ARGS, "|"))', "a.luau")
    assert res.returncode == 0 and res.stdout.strip() == "a.luau", res  # the path is the snippet's, not run
    res = sandbox.run("a.luau", "-e", "print(1)")
    assert res.returncode == 0 and res.stdout.strip() == "script\t-e|print(1)", res  # the -e is the script's


@pytest.mark.story(*STORY, ac=3)
def test_a_fault_in_the_snippet_names_the_chunk_eval(sandbox):
    """A fault in the snippet names the chunk `<eval>`."""
    res = sandbox.eval('local x = 1\nerror("boom")')
    assert res.returncode == 1 and "<eval>" in res.stderr and ":2:" in res.stderr and "boom" in res.stderr, res
    syntax = sandbox.eval("local x = = 1")
    assert syntax.returncode == 1 and "<eval>" in syntax.stderr, syntax


@pytest.mark.story(*STORY, ac=4)
def test_permissions_work_as_for_a_script_with_call_site_eval_line(sandbox):
    """Permissions work as for a script: an unallowed module is asked about or refused, with the call site `<eval>:<line>` and the source line."""
    res = sandbox.eval('local a = 1\nlocal fs = require("@neoc/fs")')
    assert res.returncode == 1 and "<eval>:2" in res.flat_stderr, res
    assert 'local fs = require("@neoc/fs")' in res.stderr  # the source line
    child = sandbox.spawn("run", "-e", 'local a = 1\nlocal fs = require("@neoc/fs")')
    prompt = answer_prompt(child, "n")
    finish(child)
    assert "<eval>:2" in flat(prompt) and 'local fs = require("@neoc/fs")' in prompt
    assert sandbox.run("--allow", "@neoc/fs", "-e", 'require("@neoc/fs") print("ok")').stdout.strip() == "ok"


@pytest.mark.story(*STORY, ac=5)
def test_arguments_after_the_source_reach_the_snippet(sandbox):
    """The arguments after the source are the snippet's, as for a script ([Pass arguments to a script](021-pass-arguments-to-a-script.md)): `neoc run -e 'print(...)' a b`."""
    res = sandbox.eval('print(table.concat(_NEOC_ARGS, "|"))', "x", "y")
    assert res.returncode == 0 and res.stdout.strip() == "x|y", res
    res = sandbox.eval('print(table.concat(_NEOC_ARGS, "|"))', "--", "x", "--allow")
    assert res.returncode == 0 and res.stdout.strip() == "--|x|--allow", res
    assert sandbox.eval("print(_NEOC_ARGS)").stdout.strip() == "nil"


@pytest.mark.story(*STORY, ac=6)
def test_require_finds_luau_files_from_the_working_directory(sandbox):
    """`require` finds Luau files from the working directory."""
    sandbox.write("greet.luau", 'return "hello from a file"')
    sandbox.write("sub/inner.luau", 'return "inner"')
    assert sandbox.eval('print(require("greet"), require("sub.inner"))').stdout.strip() == "hello from a file\tinner"

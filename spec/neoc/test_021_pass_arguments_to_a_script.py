"""Story 021: Pass arguments to a script."""
import os
import shutil

import pytest

STORY = ("neoc", "021")

SHOW = 'print(_NEOC_ARGS == nil and "nil" or table.concat(_NEOC_ARGS, "|"))'


@pytest.mark.story(*STORY, ac=1)
def test_arguments_after_dashdash_are_in_neoc_args_from_1(sandbox):
    """`neoc run script.lua -- a b` gives the script a global table `_NEOC_ARGS` holding `"a"` and `"b"`, counted from 1."""
    res = sandbox.script('print(#_NEOC_ARGS, _NEOC_ARGS[1], _NEOC_ARGS[2], _NEOC_ARGS[0], type(_NEOC_ARGS))', "--", "a", "b")
    assert res.stdout.strip() == "2\ta\tb\tnil\ttable", res


@pytest.mark.story(*STORY, ac=2)
def test_with_no_arguments_neoc_args_is_nil_not_an_empty_table(sandbox):
    """With no arguments the global `_NEOC_ARGS` is absent (nil), not an empty table."""
    assert sandbox.script(SHOW).stdout.strip() == "nil"
    assert sandbox.script(SHOW, "--").stdout.strip() == "nil"


@pytest.mark.story(*STORY, ac=3)
def test_a_package_and_eval_receive_arguments_the_same_way(sandbox):
    """A package (`neoc run app.zip -- a b`) and `neoc run -e` receive arguments the same way."""
    zipped = sandbox.make_zip("app.zip", {"main.luau": SHOW})
    assert sandbox.run(zipped, "--", "a", "b").stdout.strip() == "a|b"
    assert sandbox.eval(SHOW, "--", "a", "b").stdout.strip() == "a|b"


@pytest.mark.story(*STORY, ac=4)
def test_a_compiled_executable_takes_every_argument_as_the_scripts(sandbox):
    """A compiled executable takes every argument after its own name as the script's arguments, with no `--`, and does not interpret them as neoc flags (`./app --allow x` passes `--allow` and `x` to the script)."""
    sandbox.write("app/main.luau", SHOW)
    assert sandbox.neoc("compile", "app").returncode == 0
    exe = sandbox.work / "app" / "app"
    assert sandbox.neoc("one", "two", exe=exe, cwd=sandbox.root).stdout.strip() == "one|two"
    assert sandbox.neoc("--allow", "x", exe=exe, cwd=sandbox.root).stdout.strip() == "--allow|x"
    assert sandbox.neoc("-A", "--help", "run", exe=exe, cwd=sandbox.root).stdout.strip() == "-A|--help|run"
    assert sandbox.neoc(exe=exe, cwd=sandbox.root).stdout.strip() == "nil"


@pytest.mark.story(*STORY, ac=5)
def test_arguments_after_dashdash_are_not_read_as_neoc_flags(sandbox):
    """Arguments after `--` are not read as neoc flags."""
    res = sandbox.script('print(table.concat(_NEOC_ARGS, "|"))\nprint((pcall(require, "std:fs")))', "--", "--allow", "std:fs", "-A", "--no-prompt")
    assert res.returncode == 0 and res.stdout.splitlines() == ["--allow|std:fs|-A|--no-prompt", "false"], res

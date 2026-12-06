"""Story 026: Run scripts as plain Luau text."""
import pytest

STORY = ("neoc", "026")


@pytest.mark.story(*STORY, ac=1)
@pytest.mark.parametrize("prefix", ["#!/usr/bin/env neoc\n", "﻿"], ids=["shebang", "byte-order-mark"])
def test_a_shebang_or_bom_script_runs_and_keeps_its_line_numbers(sandbox, prefix):
    """A script starting with a shebang line (`#!/usr/bin/env neoc`), or saved with a byte-order mark, runs, and an error on its line 3 still says line 3."""
    body = 'print("ran")\nlocal x = 1\nerror("on line three")\n'
    if prefix.startswith("#!"):
        body = 'print("ran")\nerror("on line three")\n'  # the shebang is line 1: the error is on line 3
    sandbox.write("main.luau", prefix + body)
    res = sandbox.run("main.luau")
    assert res.stdout.strip() == "ran" and res.returncode == 1, res
    assert "main.luau:3: on line three" in res.stderr and "[string" not in res.stderr, res


@pytest.mark.story(*STORY, ac=2)
def test_luau_types_interpolation_and_continue_are_accepted_and_types_unchecked(sandbox):
    """Luau type annotations, string interpolation and `continue` are accepted; annotations are not checked at run time."""
    res = sandbox.script('type Point = { x: number, y: number }\n'
                         'local function norm(p: Point): number return p.x + p.y end\n'
                         'local n: number = 3\n'
                         'print(`n is {n}, sum is {norm({ x = 1, y = 2 })}`)\n'
                         'for i = 1, 5 do if i % 2 == 0 then continue end print(i) end\n'
                         'local wrong: string = 5 :: any\nprint(wrong)')
    assert res.returncode == 0, res
    assert res.stdout.splitlines() == ["n is 3, sum is 3", "1", "3", "5", "5"], res


@pytest.mark.story(*STORY, ac=3)
def test_a_file_with_compiled_bytecode_is_refused_and_never_run(sandbox):
    """A file that holds compiled bytecode is refused (the message says it is binary) and never run."""
    sandbox.write("blob.luau", b"\x06\x05\x01print_not_run\x00\x01\x02")
    res = sandbox.run("blob.luau")
    assert res.returncode == 1 and "binary" in res.stderr, res


@pytest.mark.story(*STORY, ac=4)
def test_a_neoc_path_is_refused_before_anything_runs(sandbox):
    """A path ending in `.neoc` is refused before anything runs, with a plain message that `neoc run` runs Lua scripts only."""
    sandbox.write("old.neoc", 'print("never")')
    res = sandbox.run("old.neoc")
    assert res.returncode == 1 and res.stdout == "", res
    assert "`neoc run` runs Lua (`.lua`) scripts only" in res.stderr


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.parametrize("args", [["build"], ["check", "x.luau"], ["fmt"], ["lsp"], ["run", "--lua", "x.luau"], ["run", "--neoc", "x.luau"]])
def test_the_retired_languages_commands_and_flags_are_usage_errors(sandbox, args):
    """The old subcommands and flags of the retired language (`build`, `check`, `fmt`, `lsp`, `--lua`, `--neoc` and others) are command-line usage errors."""
    sandbox.write("x.luau", 'print("never")')
    res = sandbox.neoc(*args)
    assert res.returncode == 2 and "never" not in res.stdout, res

"""Story 003: Grant modules with flags."""
import pytest

from harness.runner import PROMPT_END, finish, flat

STORY = ("neoc", "003")

TWO = ('local ok1 = pcall(require, "@neoc/http")\nlocal ok2 = pcall(require, "@neoc/json")\n'
       'local ok3 = pcall(require, "@neoc/fs")\nprint(ok1, ok2, ok3)')


@pytest.mark.story(*STORY, ac=1)
def test_allow_allows_that_module_for_this_run_and_nothing_else(sandbox):
    """`--allow @neoc/http` allows `@neoc/http` for this run and nothing else."""
    res = sandbox.script(TWO, "--allow", "@neoc/http")
    assert res.stdout.split() == ["true", "false", "false"], res
    assert not (sandbox.work / "neoc.json").exists()
    assert sandbox.run("main.luau").stdout.split() == ["false", "false", "false"]  # for this run only


@pytest.mark.story(*STORY, ac=2)
def test_allow_can_be_repeated_or_comma_separated(sandbox):
    """`--allow` can be repeated or given comma-separated names (`--allow @neoc/http,@neoc/fs`) with the same result."""
    sandbox.write("main.luau", TWO)
    repeated = sandbox.run("--allow", "@neoc/http", "--allow", "@neoc/fs", "main.luau")
    comma = sandbox.run("--allow", "@neoc/http,@neoc/fs", "main.luau")
    assert repeated.stdout.split() == comma.stdout.split() == ["true", "false", "true"], (repeated, comma)


@pytest.mark.story(*STORY, ac=3)
def test_allow_adds_to_neoc_json_and_flag_order_does_not_matter(sandbox):
    """`--allow` adds to what `neoc.json` allows; the order of neoc's flags does not matter. neoc's flags come before the script: every argument after the script is the script's, so `neoc run main.luau --allow x` gives the script `--allow` and `x` and grants nothing, as `lute run` hands them over ([decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md))."""
    sandbox.write("neoc.json", '{ "allow": ["@neoc/json"] }')
    sandbox.write("main.luau", TWO)
    a = sandbox.run("--allow", "@neoc/http", "--no-prompt", "--allow", "@neoc/fs", "main.luau")
    b = sandbox.run("--no-prompt", "--allow", "@neoc/fs", "--allow", "@neoc/http", "main.luau")
    assert a.stdout.split() == b.stdout.split() == ["true", "true", "true"], (a, b)


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.story("neoc", "021", ac=5)
def test_an_allow_after_the_script_is_the_scripts_argument_and_grants_nothing(sandbox):
    """`--allow` adds to what `neoc.json` allows; the order of neoc's flags does not matter. neoc's flags come before the script: every argument after the script is the script's, so `neoc run main.luau --allow x` gives the script `--allow` and `x` and grants nothing, as `lute run` hands them over ([decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md))."""
    res = sandbox.script('print(table.concat(_NEOC_ARGS, "|"))\nprint((pcall(require, "@neoc/fs")))', "--no-prompt",
                         args=["--allow", "@neoc/fs"])
    assert res.returncode == 0 and res.stdout.splitlines() == ["--allow|@neoc/fs", "false"], res


@pytest.mark.story(*STORY, ac=4)
def test_allow_all_allows_every_module_without_asking(sandbox):
    """`-A` (`--allow-all`) allows every module for the run without asking."""
    sandbox.write("main.luau", TWO)
    for flag in ("-A", "--allow-all"):
        res = sandbox.run(flag, "main.luau")
        assert res.stdout.split() == ["true", "true", "true"], res
    child = sandbox.spawn("run", "-A", "main.luau")
    text, status = finish(child)
    assert PROMPT_END not in text and status == 0


@pytest.mark.story(*STORY, ac=5)
def test_no_prompt_refuses_even_at_a_terminal(sandbox):
    """`--no-prompt` makes an unallowed module a refusal even at a terminal."""
    sandbox.write("main.luau", 'require("@neoc/fs")\nprint("RA" .. "N")')
    child = sandbox.spawn("run", "--no-prompt", "main.luau")
    text, status = finish(child)  # would stall on a prompt
    assert PROMPT_END not in text and "RAN" not in text and status == 1
    assert "permission denied" in flat(text)


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.parametrize("flags", [("-A", "--no-prompt"), ("--no-prompt", "-A")])
def test_allow_all_wins_over_no_prompt(sandbox, flags):
    """When `-A` and `--no-prompt` are given together, everything is allowed: `-A` wins."""
    res = sandbox.script(TWO, *flags)
    assert res.stdout.split() == ["true", "true", "true"], res


@pytest.mark.story(*STORY, ac=7)
def test_an_unknown_namespaced_name_in_a_flag_is_an_error_and_the_script_does_not_start(sandbox):
    """A namespaced module name that does not exist in a flag (`@neoc/jsn`) is an error that names the flag and lists the closest names, and the script does not start."""
    res = sandbox.script('print("started")', "--allow", "@neoc/jsn")
    assert res.returncode == 1 and "started" not in res.stdout, res
    assert "--allow" in res.stderr and "@neoc/jsn" in res.stderr
    assert 'did you mean "@neoc/json"' in res.flat_stderr


@pytest.mark.story(*STORY, ac=8)
@pytest.mark.native
def test_allow_by_bare_name_allows_a_native_library(sandbox, native_libs):
    """`--allow my_lib` allows the native library `my_lib` by its bare name."""
    sandbox.put_native(native_libs.good)
    sandbox.write("main.luau", 'local m = require("hello_native")\nprint(m.add(2, 3))')
    denied = sandbox.run("main.luau")
    assert denied.returncode == 1 and "permission denied" in denied.output, denied
    allowed = sandbox.run("--allow", "hello_native", "main.luau")
    assert allowed.returncode == 0 and allowed.stdout.strip() == "5", allowed


@pytest.mark.story(*STORY, ac=9)
@pytest.mark.parametrize("command", [["compile"], ["bundle", "main.luau", "-o", "out.luau"]])
@pytest.mark.parametrize("flag", [["--allow", "@neoc/json"], ["-A"], ["--no-prompt"]])
def test_compile_and_bundle_take_none_of_these_flags(sandbox, command, flag):
    """`neoc compile` and `neoc bundle` take none of these flags."""
    sandbox.write("main.luau", 'print("x")')
    res = sandbox.neoc(*(command + flag))
    assert res.returncode == 2 and "unexpected argument" in res.stderr, res

"""Story 016: Run a compiled executable under zero trust."""
import json

import pytest

from harness.runner import answer_prompt, finish, flat, PROMPT_END

STORY = ("neoc", "016")

PROBE = ('local out = {}\nfor _, m in ipairs({"@neoc/json", "@neoc/fs", "@neoc/text"}) do\n'
         '  out[#out + 1] = tostring((pcall(require, m)))\nend\nprint(table.concat(out, " "))')


def compile_app(sandbox, name="app", main=PROBE, allow=None):
    sandbox.write("%s/main.luau" % name, main)
    if allow is not None:
        sandbox.write("%s/neoc.json" % name, json.dumps({"allow": allow}))
    res = sandbox.neoc("compile", name)
    assert res.returncode == 0, res
    return sandbox.work / name / name


def lib_compile(sandbox, allow_flags, build_extra="", name="built"):
    """Build an executable from main.luau with a script that uses @neoc/compile (what a platform script does)."""
    sandbox.write("main.luau", PROBE)
    sandbox.write("build.luau", 'local c = require("@neoc/compile")\n%s\nassert(c.bundle({ entrypoint = "main.luau", output = "%s" }))' % (build_extra, name))
    res = sandbox.run("--allow", "@neoc/compile," + allow_flags if allow_flags else "@neoc/compile", "build.luau")
    assert res.returncode == 0, res
    return sandbox.work / name


def run_exe(sandbox, exe, *args, **kw):
    return sandbox.neoc(*args, exe=exe, cwd=kw.pop("cwd", sandbox.root), **kw)


@pytest.mark.story(*STORY, ac=1)
def test_neoc_compile_carries_the_modules_in_neoc_json(sandbox):
    """The executable carries the modules in `neoc.json`..."""
    exe = compile_app(sandbox, allow=["@neoc/json"])
    assert run_exe(sandbox, exe).stdout.split() == ["true", "false", "false"]


@pytest.mark.story(*STORY, ac=1)
def test_a_lib_compile_build_carries_the_allow_flags(sandbox):
    """...the `--allow` flags... present at build time."""
    exe = lib_compile(sandbox, "@neoc/json,@neoc/text")
    assert run_exe(sandbox, exe).stdout.split() == ["true", "false", "true"]


@pytest.mark.story(*STORY, ac=1)
def test_a_lib_compile_build_carries_the_allow_always_answers(sandbox):
    """...and the allow always answers present at build time."""
    sandbox.write("main.luau", PROBE)
    sandbox.write("build.luau", 'require("@neoc/json")\nlocal c = require("@neoc/compile")\nassert(c.bundle({ entrypoint = "main.luau", output = "built" }))')
    child = sandbox.spawn("run", "--allow", "@neoc/compile", "build.luau")
    answer_prompt(child, "a")  # @neoc/json: allow always
    assert finish(child)[1] == 0
    assert run_exe(sandbox, sandbox.work / "built").stdout.split() == ["true", "false", "false"]


@pytest.mark.story(*STORY, ac=2)
def test_the_executable_never_carries_an_allow_once_answer(sandbox):
    """The executable never carries an allow once answer."""
    sandbox.write("main.luau", PROBE)
    sandbox.write("build.luau", 'require("@neoc/json")\nlocal c = require("@neoc/compile")\nassert(c.bundle({ entrypoint = "main.luau", output = "built" }))')
    child = sandbox.spawn("run", "--allow", "@neoc/compile", "build.luau")
    answer_prompt(child, "o")  # @neoc/json: allow once
    assert finish(child)[1] == 0
    assert run_exe(sandbox, sandbox.work / "built").stdout.split() == ["false", "false", "false"]


@pytest.mark.story(*STORY, ac=3)
def test_the_executable_never_prompts_even_at_a_terminal(sandbox):
    """The executable never prompts, even at a terminal."""
    exe = compile_app(sandbox, main='require("@neoc/fs")\nprint("RA" .. "N")', allow=[])
    child = sandbox.spawn(exe=exe)
    text, status = finish(child)  # a prompt would stall here
    assert PROMPT_END not in text and "RAN" not in text and status == 1 and "permission denied" in flat(text)


@pytest.mark.story(*STORY, ac=4)
def test_a_module_outside_the_carried_set_is_refused_saying_it_was_built_without_it(sandbox):
    """A module outside the carried set is refused with an error that says the executable was built without it, and that the fix is to rebuild with the module allowed."""
    exe = compile_app(sandbox, main='require("@neoc/fs")', allow=["@neoc/json"])
    res = run_exe(sandbox, exe)
    assert res.returncode == 1, res
    err = res.flat_stderr
    assert 'permission denied for module "@neoc/fs"' in err and "this executable was built without it" in err
    assert 'Rebuild it with "@neoc/fs" allowed (neoc.json, --allow @neoc/fs or -A)' in err


@pytest.mark.story(*STORY, ac=5)
def test_the_refusal_shows_the_call_site(sandbox):
    """The refusal shows the call site."""
    exe = compile_app(sandbox, main='local x = 1\nlocal fs = require("@neoc/fs")', allow=[])
    res = run_exe(sandbox, exe)
    assert res.returncode == 1, res
    # the require is on line 2 of the app's main.luau; "<file>:<line>" must point at it, not at somewhere inside neoc
    assert "main.luau:2" in res.flat_stderr or "<chunk>:2" in res.flat_stderr, res.stderr


@pytest.mark.story(*STORY, ac=6)
def test_flags_and_a_neoc_json_beside_it_cannot_widen_an_executable(sandbox):
    """An executable cannot be given more modules at run time by flags or a `neoc.json` beside it: its arguments are the script's, and neoc's own command line is not parsed."""
    exe = compile_app(sandbox, main='print(table.concat(_NEOC_ARGS or {}, " "))\nlocal ok = pcall(require, "@neoc/fs")\nprint(ok)', allow=[])
    beside = sandbox.root / "beside"
    beside.mkdir()
    (beside / "neoc.json").write_text('{ "allow": ["@neoc/fs"] }')
    for args in (["--allow", "@neoc/fs"], ["-A"], ["--allow=@neoc/fs", "--no-prompt"]):
        res = run_exe(sandbox, exe, *args, cwd=beside)
        assert res.returncode == 0 and res.stdout.splitlines() == [" ".join(args), "false"], res

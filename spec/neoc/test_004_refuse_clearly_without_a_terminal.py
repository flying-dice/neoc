"""Story 004: Be refused clearly when there is nobody to ask."""
import pytest

from harness import target
from harness.runner import PROMPT_END, finish, flat

STORY = ("neoc", "004")

SCRIPT = 'print("before")\nlocal fs = require("@neoc/fs")\nprint("RA" .. "N")'


def tree(root):
    return sorted(str(p.relative_to(root)) for p in root.rglob("*"))


@pytest.mark.story(*STORY, ac=1)
def test_with_no_terminal_an_unallowed_module_does_not_wait_for_input(sandbox):
    """When stdin or stderr is not a terminal (CI, a pipe, a redirect) and an unallowed module is required, the run does not wait for input."""
    sandbox.write("main.luau", SCRIPT)
    # stdin is a pipe that never closes content: a prompt would read it, and "o" would allow the module
    piped = sandbox.run("main.luau", stdin="o\n", timeout=30)
    assert piped.returncode == 1 and "RAN" not in piped.stdout and PROMPT_END not in piped.output, piped
    if target.is_docker():
        pytest.skip("docker target: the piped half passed; `docker run -t` makes stdin, stdout and stderr one terminal, so "
                    "'stdin a terminal, stderr a file' cannot be set up (the local target runs it)")
    # stdin is a terminal but stderr is redirected to a file
    child = sandbox.spawn("-c", 'exec "$0" run main.luau 2> err.txt', sandbox.neoc_bin, exe="/bin/sh")
    text, status = finish(child)  # would stall at a prompt
    assert status == 1 and PROMPT_END not in text and "RAN" not in text
    assert "permission denied" in sandbox.read("err.txt")


@pytest.mark.story(*STORY, ac=2)
def test_the_same_refusal_happens_with_no_prompt_at_a_terminal(sandbox):
    """The same refusal happens with `--no-prompt` at a terminal."""
    sandbox.write("main.luau", SCRIPT)
    child = sandbox.spawn("run", "--no-prompt", "main.luau")
    text, status = finish(child)
    assert status == 1 and PROMPT_END not in text and "permission denied" in flat(text)


@pytest.mark.story(*STORY, ac=3)
def test_the_error_names_the_module_the_call_site_and_the_three_fixes(sandbox):
    """The error names the module, shows the file, line and column of the `require` and the source line, and lists three fixes: add the module to `"allow"` in `neoc.json`, run with `--allow <module>`, or run with `-A`."""
    res = sandbox.script(SCRIPT)
    err = res.flat_stderr
    assert 'permission denied for module "@neoc/fs"' in err
    assert "main.luau:2:12" in err  # file, line and column of the require
    assert 'local fs = require("@neoc/fs")' in res.stderr  # the source line
    assert 'Add "@neoc/fs" to "allow" in neoc.json, run with --allow @neoc/fs, or run with -A' in err
    assert "neoc::E0004" in err


@pytest.mark.story(*STORY, ac=3)
def test_the_framed_snippet_shows_the_file_that_made_the_require(sandbox):
    """...shows the file, line and column of the `require` and the source line (the one in the file that required it)."""
    sandbox.write("other.luau", 'local fs = require("@neoc/fs") -- text-from-other-file\nreturn fs')
    sandbox.write("main.luau", 'local x = 1 -- text-from-main-file\nlocal o = require("other")')
    res = sandbox.run("main.luau")
    assert res.returncode == 1 and "other.luau:1" in res.stderr
    assert "text-from-other-file" in res.stderr and "text-from-main-file" not in res.stderr


@pytest.mark.story(*STORY, ac=4)
def test_the_process_exits_with_status_1(sandbox):
    """The process exits with status 1."""
    assert sandbox.script(SCRIPT).returncode == 1


@pytest.mark.story(*STORY, ac=5)
def test_a_script_that_catches_the_error_with_pcall_reads_the_same_message(sandbox):
    """A script that catches the error with `pcall` can read the same message."""
    res = sandbox.script('local ok, err = pcall(require, "@neoc/fs")\nprint(ok)\nprint(tostring(err))')
    assert res.returncode == 0
    assert res.stdout.startswith("false\n")
    caught = flat(res.stdout)
    assert 'permission denied for module "@neoc/fs"' in caught
    assert 'Add "@neoc/fs" to "allow" in neoc.json, run with --allow @neoc/fs, or run with -A' in caught


@pytest.mark.story(*STORY, ac=6)
def test_a_refusal_writes_nothing_to_disk(sandbox):
    """A refusal writes nothing to disk."""
    sandbox.write("main.luau", SCRIPT)
    before = (tree(sandbox.work), tree(sandbox.home))
    res = sandbox.run("main.luau")
    assert res.returncode == 1
    assert (tree(sandbox.work), tree(sandbox.home)) == before

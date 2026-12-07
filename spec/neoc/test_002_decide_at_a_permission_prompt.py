"""Story 002: Decide at a permission prompt."""
import json
import os

import pytest

from harness import target
from harness.runner import PROMPT_END, answer_prompt, finish, flat

STORY = ("neoc", "002")

FS_SCRIPT = 'local fs = require("@neoc/fs")\nprint("RA" .. "N")'  # the frame shows source text, so the marker is built
CATCH_SCRIPT = ('local ok, err = pcall(require, "@neoc/fs")\nprint("first", ok)\n'
                'local ok2 = pcall(require, "@neoc/fs")\nprint("second", ok2)')


def ask(sandbox, answer, *args, script="main.luau"):
    child = sandbox.spawn("run", script, *args)
    prompt = answer_prompt(child, answer)
    text, status = finish(child)
    return prompt, text, status


@pytest.mark.story(*STORY, ac=1)
def test_the_prompt_names_the_module_the_call_site_and_goes_to_stderr(sandbox):
    """When stdin and stderr are both terminals and an unallowed module is first required, the script pauses and the prompt (written to stderr) names the module, the file and line of the `require`, and the source line."""
    if target.is_docker():
        pytest.skip("docker target: `docker run -t` gives the container one terminal for stdin, stdout and stderr, so "
                    "'stdout to a file, stdin and stderr a terminal' cannot be set up; the local target runs it")
    sandbox.write("main.luau", 'print("start")\nlocal fs = require("@neoc/fs")\nprint("loaded")')
    # stdout goes to a file, stdin and stderr stay the terminal: the prompt must still appear, and only there.
    child = sandbox.spawn("-c", 'exec "$0" run main.luau > out.txt', sandbox.neoc_bin, exe="/bin/sh")
    prompt = answer_prompt(child, "o")
    text, status = finish(child)
    assert "neoc wants to load @neoc/fs" in prompt
    assert "main.luau:2" in prompt
    assert 'local fs = require("@neoc/fs")' in prompt
    assert status == 0
    assert sandbox.read("out.txt") == "start\nloaded\n"  # the script's stdout is clean


@pytest.mark.story(*STORY, ac=2)
@pytest.mark.parametrize("answer", ["n", "no", "", None], ids=["n", "no", "enter", "end-of-input"])
def test_no_enter_and_end_of_input_refuse(sandbox, answer):
    """Answering `n`, `no` or pressing Enter refuses: the `require` raises an error that says it was denied and how to allow the module. End of input also refuses."""
    sandbox.write("main.luau", FS_SCRIPT)
    _, text, status = ask(sandbox, answer)
    assert status == 1
    assert "permission denied" in flat(text) and "RAN" not in text
    assert "--allow @neoc/fs" in flat(text)
    assert not (sandbox.work / "neoc.json").exists()


@pytest.mark.story(*STORY, ac=3)
def test_allow_once_holds_for_the_run_from_any_call_site_and_the_next_run_asks_again(sandbox):
    """Answering `o` (allow once) lets the module load for the rest of this run from any call site, and the next run asks again."""
    sandbox.write("other.luau", 'return require("@neoc/fs")')
    sandbox.write("main.luau", 'local a = require("@neoc/fs")\nlocal b = require("other")\nprint("both", a == b)')
    prompt, text, status = ask(sandbox, "o")
    assert status == 0 and "both" in text and text.count(PROMPT_END) == 0  # asked once only (the prompt is `before`)
    assert not (sandbox.work / "neoc.json").exists()
    again = ask(sandbox, "o")
    assert "neoc wants to load @neoc/fs" in again[0]


@pytest.mark.story(*STORY, ac=4)
def test_allow_always_is_remembered_in_neoc_json(sandbox):
    """Answering `a` (allow always) lets the module load and adds it to the place that remembers it (`neoc.json`), so the next run does not ask."""
    sandbox.write("main.luau", FS_SCRIPT)
    prompt, text, status = ask(sandbox, "a")
    assert status == 0 and "RAN" in text
    assert json.loads(sandbox.read("neoc.json")) == {"allow": ["@neoc/fs"]}
    res = sandbox.run("main.luau")  # no terminal, no flag: it only runs if the file allows it
    assert res.returncode == 0 and "RAN" in res.stdout, res


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.skipif(hasattr(os, "geteuid") and os.geteuid() == 0, reason="root can write a read-only folder")
def test_allow_always_that_cannot_write_warns_and_allows_for_this_run_only(sandbox):
    """If that file cannot be written, neoc warns and allows the module for this run only."""
    sandbox.write("main.luau", FS_SCRIPT)
    sandbox.work.chmod(0o555)
    try:
        prompt, text, status = ask(sandbox, "a")
    finally:
        sandbox.work.chmod(0o755)
    assert status == 0 and "RAN" in text
    assert "warning" in text and "cannot write" in flat(text) and "allowed for this run only" in flat(text)
    assert not (sandbox.work / "neoc.json").exists()


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.parametrize("answer,allowed", [("N", False), ("NO", False), ("O", True), ("ONCE", True), ("Once", True),
                                            ("A", True), ("ALWAYS", True), ("always", True)])
def test_answers_are_case_insensitive_and_words_work(sandbox, answer, allowed):
    """Answers are case-insensitive, and the words `once` and `always` work as well as the letters."""
    sandbox.write("main.luau", FS_SCRIPT)
    _, text, status = ask(sandbox, answer)
    assert (status == 0) == allowed, text


@pytest.mark.story(*STORY, ac=5)
def test_any_other_answer_asks_again(sandbox):
    """Any other answer asks again."""
    sandbox.write("main.luau", FS_SCRIPT)
    child = sandbox.spawn("run", "main.luau")
    answer_prompt(child, "maybe")
    child.expect(PROMPT_END)  # a second prompt
    child.sendline("what")
    child.expect(PROMPT_END)  # and a third
    child.sendline("o")
    text, status = finish(child)
    assert status == 0 and "RAN" in text


@pytest.mark.story(*STORY, ac=6)
def test_a_module_is_asked_about_once_and_a_refusal_holds_for_the_run(sandbox):
    """A module is asked about at most once per run; a refusal also holds for the rest of the run."""
    sandbox.write("main.luau", CATCH_SCRIPT)
    child = sandbox.spawn("run", "main.luau")
    answer_prompt(child, "n")
    text, status = finish(child)  # a second prompt would stall here until the timeout
    assert PROMPT_END not in text
    assert "first\tfalse" in text and "second\tfalse" in text and status == 0


@pytest.mark.story(*STORY, ac=7)
def test_eval_asks_in_the_same_way_with_call_site_eval_1(sandbox):
    """`neoc run -e` asks in the same way, with the call site `<eval>:1`."""
    child = sandbox.spawn("run", "-e", 'local fs = require("@neoc/fs") print("loaded")')
    prompt = answer_prompt(child, "o")
    text, status = finish(child)
    assert "<eval>:1" in prompt and "@neoc/fs" in prompt
    assert status == 0 and "loaded" in text


@pytest.mark.story(*STORY, ac=8)
def test_the_prompt_names_the_file_an_always_answer_will_write(sandbox):
    """The prompt names the file an `a` answer will write (relative to the working directory when it is inside it)."""
    sandbox.write("main.luau", FS_SCRIPT)
    prompt, _, _ = ask(sandbox, "n")
    assert "(writes neoc.json)" in flat(prompt)
    # a neoc.json found above the working directory is outside it: named in full
    sandbox.write("neoc.json", '{ "allow": [] }')
    sandbox.write("sub/main.luau", FS_SCRIPT)
    child = sandbox.spawn("run", "main.luau", cwd=sandbox.work / "sub")
    prompt = answer_prompt(child, "n")
    finish(child)
    assert "(writes /" in flat(prompt) and "neoc.json)" in flat(prompt)
    assert "(writes neoc.json)" not in flat(prompt)


@pytest.mark.story(*STORY, ac=9)
def test_a_script_reading_stdin_still_receives_what_was_typed_after_the_answer(sandbox):
    """A script that reads standard input itself still receives everything typed after the answer: neoc reads the answer a byte at a time and keeps nothing back."""
    sandbox.write("main.luau", 'local fs = require("@neoc/fs")\nlocal s = fs.read("/dev/stdin")\nprint("GOT[" .. tostring(s) .. "]")')
    child = sandbox.spawn("run", "main.luau")
    answer_prompt(child, "o\nhello\nworld")  # the answer and the script's own input arrive together
    import time
    time.sleep(0.5)
    child.sendeof()
    text, status = finish(child)
    assert status == 0
    assert "hello" in text and "world" in text and "GOT[" in text

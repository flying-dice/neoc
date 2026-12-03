"""Story 025: Workers never get more than the script that started them."""
import pytest

from harness.runner import PROMPT_END, answer_prompt, finish, flat

STORY = ("neoc", "025")


def spawn_script(worker, after=""):
    return ('local thread = require("std:thread")\nlocal h = thread.spawn([[\n%s\n]])\nlocal r, e = pcall(function() return h:await() end)\n%s' % (worker, after))


def run_worker(sandbox, worker, *flags, after=""):
    sandbox.write("main.luau", spawn_script(worker, after))
    return sandbox.run("main.luau", "--allow", ",".join(("std:thread",) + flags[:1]) if flags else "std:thread", *flags[1:])


@pytest.mark.story(*STORY, ac=1)
def test_a_worker_can_load_exactly_the_modules_the_run_allowed(sandbox):
    """A worker can load exactly the modules the run allowed (flags, `neoc.json`, the trust store, answers so far) and no others."""
    sandbox.write("neoc.json", '{ "allow": ["lib:text"] }')
    worker = ('for _, m in ipairs({"lib:json", "lib:text", "std:fs"}) do print("worker", m, (pcall(require, m))) end')
    sandbox.write("main.luau", spawn_script(worker))
    res = sandbox.run("main.luau", "--allow", "std:thread,lib:json")
    assert res.returncode == 0, res
    assert res.stdout.splitlines() == ["worker\tlib:json\ttrue", "worker\tlib:text\ttrue", "worker\tstd:fs\tfalse"], res


@pytest.mark.story(*STORY, ac=2)
def test_a_module_a_worker_requires_unallowed_is_refused_with_the_call_site(sandbox):
    """A module a worker requires that is not allowed is asked about or refused as for the script, with the call site."""
    worker = 'local ok, err = pcall(require, "std:fs")\nprint(tostring(err))'
    sandbox.write("main.luau", spawn_script(worker))
    res = sandbox.run("main.luau", "--allow", "std:thread")
    assert res.returncode == 0, res
    out = flat(res.stdout)
    assert 'permission denied for module "std:fs"' in out and "Add" in out and "--allow std:fs" in out
    # at a terminal it asks, naming the module and the worker's call site
    sandbox.write("main2.luau", spawn_script('local fs = require("std:fs")\nprint("worker loaded")'))
    child = sandbox.spawn("run", "main2.luau", "--allow", "std:thread")
    prompt = answer_prompt(child, "o")
    text, status = finish(child)
    assert "neoc wants to load std:fs" in prompt and "thread:worker:1" in prompt  # the worker's chunk and line
    assert status == 0 and "worker loaded" in text


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.parametrize("answer,allowed", [("o", True), ("a", True), ("n", False)], ids=["once", "always", "no"])
def test_an_answer_given_for_a_worker_holds_for_the_script_and_other_workers(sandbox, answer, allowed):
    """An answer given for a worker (allow once, allow always, no) holds for the script and every other worker for the rest of the run."""
    sandbox.write("main.luau", 'local thread = require("std:thread")\n'
                               'local a = thread.spawn([[ print("first worker", (pcall(require, "std:fs"))) ]])\n'
                               'a:await()\n'
                               'local b = thread.spawn([[ print("second worker", (pcall(require, "std:fs"))) ]])\n'
                               'b:await()\n'
                               'print("script", (pcall(require, "std:fs")))')
    child = sandbox.spawn("run", "main.luau", "--allow", "std:thread")
    answer_prompt(child, answer)
    text, status = finish(child)  # a second prompt would stall here
    assert PROMPT_END not in text and status == 0, text
    word = "true" if allowed else "false"
    assert "first worker\t%s" % word in text and "second worker\t%s" % word in text and "script\t%s" % word in text, text


@pytest.mark.story(*STORY, ac=4)
def test_a_worker_finds_luau_files_as_its_parent_does_and_has_the_same_globals_removed(sandbox):
    """A worker finds Luau files and native libraries as its parent does, and is subject to the same unsafe-globals removal."""
    sandbox.write("shared_mod.luau", 'return "found by the worker"')
    worker = ('print(require("shared_mod"))\n'
              'print(load, loadstring, dofile, loadfile, getfenv, setfenv, newproxy, module, collectgarbage, gcinfo, io, os, debug, utf8, string.dump, coroutine.close)\n'
              'print(package.path)')
    sandbox.write("main.luau", spawn_script(worker))
    res = sandbox.run("main.luau", "--allow", "std:thread", env={"LUA_PATH": "./?.luau"})
    lines = res.stdout.splitlines()
    assert res.returncode == 0 and lines[0] == "found by the worker", res
    assert lines[1].split("\t") == ["nil"] * 16, res
    assert lines[2] == "./?.luau"  # LUA_PATH reaches the worker too


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_a_worker_finds_native_libraries_as_its_parent_does(sandbox, native_libs):
    """...and native libraries."""
    sandbox.put_native(native_libs.good)
    worker = 'print(require("hello_native").add(2, 2))'
    sandbox.write("main.luau", spawn_script(worker))
    res = sandbox.run("main.luau", "--allow", "std:thread,hello_native")
    assert res.returncode == 0 and res.stdout.strip() == "4", res


@pytest.mark.story(*STORY, ac=5)
def test_a_worker_of_an_embedder_is_built_with_the_embedders_choices():
    """A worker of an embedder is built with the embedder's own choices ([Embed the runtime](019-embed-the-runtime.md))."""
    pytest.skip("Rust embedding API of the library crates; not reachable through the neoc binary (black-box suite)")

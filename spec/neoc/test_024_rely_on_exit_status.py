"""Story 024: Rely on the exit status and a clean shutdown."""
import os
import signal
import subprocess
import time

import pytest

from harness import target

STORY = ("neoc", "024")

STARTS_A_PROCESS = '''local process = require("@neoc/process")
local child = assert(process.spawn({ program = "sh", args = { "-c", "sleep 300 & echo $$ $!; wait" } }))
local ids = ""
while not string.find(ids, "\\n", 1, true) do ids = ids .. assert(child:read()) end
print("ids " .. ids)
kept = child  -- a global of the script (`_G` is the built-ins, read-only as in Lute)
'''


def alive(pid):
    out = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], stdout=subprocess.PIPE, universal_newlines=True).stdout.strip()
    return bool(out) and not out.startswith("Z")


@pytest.mark.story(*STORY, ac=1)
def test_a_successful_run_exits_0(sandbox):
    """A run that succeeds exits 0."""
    assert sandbox.script('print("fine")').returncode == 0
    assert sandbox.eval("local x = 1").returncode == 0


@pytest.mark.story(*STORY, ac=2)
def test_every_failure_of_a_run_exits_1(sandbox):
    """Every failure of a run exits 1: a script error, a refused module, an invalid `neoc.json`, an unknown module name, an unreadable package, a failed test, a failed background task started with `@neoc/task`."""
    sandbox.write("raises.luau", 'error("boom")')
    sandbox.write("refused.luau", 'require("@neoc/fs")')
    sandbox.write("fine.luau", 'print(1)')
    sandbox.write("bg.luau", 'local task = require("@neoc/task")\ntask.spawn(function() error("bg fail") end)\nprint("main done")')
    sandbox.write("failing.test.lua", 'local t = require("@neoc/test")\nt.test("x", function() t.expect(1):toBe(2) end)')
    cases = {
        "script error": (["run", "raises.luau"], None),
        "refused module": (["run", "refused.luau"], None),
        "unknown module name": (["run", "--allow", "@neoc/nope", "fine.luau"], None),
        "unreadable package": (["run", sandbox.make_zip("bad.zip", {}).with_suffix(".zip").write_bytes(b"not a zip") and "bad.zip"], None),
        "failed test": (["run", "--allow", "@neoc/test", "failing.test.lua"], None),
        "background task": (["run", "--allow", "@neoc/task", "bg.luau"], None),
        "missing script": (["run", "nothere.luau"], None),
    }
    for label, (args, _) in cases.items():
        res = sandbox.neoc(*args)
        assert res.returncode == 1, (label, res)
    sandbox.write("neoc.json", "{ bad")
    assert sandbox.run("fine.luau").returncode == 1  # an invalid neoc.json


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.parametrize("args", [["bogus"], ["run", "--nope", "x.luau"], ["run", "--lua", "x.luau"],
                                  ["build", "x.luau"], ["check", "x.luau"], ["fmt"], ["lsp"], ["run", "--neoc", "x.luau"],
                                  ["run"]],
                         ids=["unknown-subcommand", "unknown-flag", "removed-flag-lua", "removed-build",
                              "removed-check", "removed-fmt", "removed-lsp", "removed-flag-neoc", "no-paths"])
def test_a_mistake_in_the_command_line_exits_2(sandbox, args):
    """A mistake in the command line (an unknown subcommand or flag, a removed flag) exits 2. (`-e` with a path is no longer a mistake: the path is the snippet's argument, decision 037.)"""
    sandbox.write("x.luau", 'print("never")')
    res = sandbox.neoc(*args)
    assert res.returncode == 2 and "never" not in res.stdout, res


@pytest.mark.story(*STORY, ac=5)
def test_a_test_that_hangs_past_its_limit_exits_124(sandbox):
    """A test that hangs past its limit exits 124."""
    sandbox.write("hang.test.lua", 'local t = require("@neoc/test")\nt.test("spins", function() while true do end end)')
    res = sandbox.run("--allow", "@neoc/test", "hang.test.lua", env={"NEOC_TEST_TIMEOUT_SECS": "1"})
    assert res.returncode == 124, res


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.skipif(os.name != "posix", reason="process ids and ps")
@pytest.mark.parametrize("name,ending,code", [
    ("ends", "", 0),
    ("raises", 'error("boom")', 1),
    ("fails.test", 'local t = require("@neoc/test")\nt.test("fails", function() t.expect(1):toBe(2) end)', 1),
    ("hangs.test", 'local t = require("@neoc/test")\nt.test("spins", function() while true do end end)', 124),
], ids=["success", "error", "failed-test", "timeout"])
def test_a_process_the_script_started_does_not_outlive_the_run(sandbox, name, ending, code):
    """A process the script started with `@neoc/process` does not outlive the run, however the run ends (success, error, failed test, timeout)."""
    sandbox.write(name + ".lua", STARTS_A_PROCESS + ending + "\n")
    args = ("run", "--allow", "@neoc/process,@neoc/test", name + ".lua")
    env = {"NEOC_TEST_TIMEOUT_SECS": "1"}
    if target.is_docker():
        # Keep the container alive after neoc exits and inspect the child IDs in
        # their own PID namespace. The same integers on the host are unrelated.
        observer = sandbox.write("observe.sh", """#!/bin/sh
neoc "$@" > child-output
result=$?
cat child-output
sed -n '/^ids /p' child-output > child-ids
read -r label child grandchild < child-ids
[ "$label" = ids ] && [ -n "$child" ] && [ -n "$grandchild" ] || exit 125
for pid in "$child" "$grandchild"; do
    tries=0
    while [ -r "/proc/$pid/stat" ]; do
        read -r stat < "/proc/$pid/stat" || break
        case "${stat##*) }" in Z*|X*) break ;; esac
        tries=$((tries + 1))
        if [ "$tries" -ge 200 ]; then echo "live PID $pid after neoc exit" >&2; exit 125; fi
        sleep 0.05
    done
done
exit "$result"
""", mode=0o755)
        observed = sandbox.neoc(*args, env=env, exe=observer)
        assert observed.returncode == code, observed
        return
    res = sandbox.neoc(*args, env=env)
    assert res.returncode == code, res
    line = [l for l in res.stdout.splitlines() if l.startswith("ids ")]
    assert line, res
    pids = [int(p) for p in line[0].split()[1:]]
    assert len(pids) == 2
    deadline = time.time() + 10
    while any(alive(p) for p in pids):
        assert time.time() < deadline, "a process outlived the run: %s" % pids
        time.sleep(0.05)


def start(sandbox, source, name="main.luau"):
    sandbox.write(name, source)
    out = open(str(sandbox.root / "out.txt"), "w")
    return subprocess.Popen([str(sandbox.neoc_bin), "run", "--allow", "@neoc/workers,@neoc/time,@neoc/fs", name], cwd=str(sandbox.work),
                            env=sandbox.env(), stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT,
                            universal_newlines=True)


def wait_ready(sandbox, proc, timeout=20):
    """The script writes ready.txt when it is up (its stdout is block-buffered into a file, so it is no signal)."""
    deadline = time.time() + timeout
    while time.time() < deadline:
        if (sandbox.work / "ready.txt").exists():
            return
        if proc.poll() is not None:
            break
        time.sleep(0.1)
    proc.kill()
    raise AssertionError("the script never got ready (rc=%r): %r" % (proc.poll(), (sandbox.root / "out.txt").read_text()))


@pytest.mark.story(*STORY, ac=7)
@pytest.mark.parametrize("sig", [signal.SIGTERM, signal.SIGINT], ids=["sigterm", "ctrl-c"])
def test_a_signal_tells_the_script_to_shut_down_and_the_run_ends_when_it_has(sandbox, sig):
    """Ctrl-C and SIGTERM do not kill the run outright: they tell the script to shut down (what `@neoc/workers` offers as `on_shutdown`), and the run ends when the script and its background work have."""
    proc = start(sandbox, 'local w = require("@neoc/workers")\nrequire("@neoc/fs").write("ready.txt", "1")\nw.on_shutdown():wait()\nprint("shutting down cleanly")')
    try:
        wait_ready(sandbox, proc)
        proc.send_signal(sig)
        proc.wait(timeout=20)
    finally:
        if proc.poll() is None:
            proc.kill()
    out = (sandbox.root / "out.txt").read_text()
    assert proc.returncode == 0, (proc.returncode, out)  # not killed by the signal: it ended by itself
    assert "shutting down cleanly" in out


@pytest.mark.story(*STORY, ac=7)
def test_a_script_that_never_waits_for_the_signal_is_still_interrupted(sandbox):
    """...any other run ends there, with status 130 (SIGINT): a script that ignores the shutdown signal still ends when it
    is sent Ctrl-C, as Lute's does (open question 21, settled)."""
    proc = start(sandbox, 'local time = require("@neoc/time")\nrequire("@neoc/fs").write("ready.txt", "1")\nwhile true do time.sleep(time.Duration.from_millis(50)) end')
    try:
        wait_ready(sandbox, proc)
        proc.send_signal(signal.SIGINT)
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
        pytest.fail("the run did not end after Ctrl-C")
    finally:
        if proc.poll() is None:
            proc.kill()
    # neoc ended the run itself, with the status of the signal (a process killed by SIGINT would read -2 here)
    assert proc.returncode == 130, (proc.returncode, (sandbox.root / "out.txt").read_text())

"""Story 023: Run test files and read the verdict."""
import re

import pytest

from harness.runner import flat

STORY = ("neoc", "023")

GOOD = ('local t = require("lib:test")\n'
        't.test("one", function() t.expect(1):toBe(1) end)\n'
        't.test("two", function() t.expect(2):toBe(2) end)')
BAD = ('local t = require("lib:test")\n'
       't.test("fine", function() t.expect(1):toBe(1) end)\n'
       't.test("broken", function() t.expect(1):toBe(2) end)')
SLOW = ('local t = require("lib:test")\nlocal time = require("std:time")\n'
        't.test("slowpoke", function() time.sleep(time.Duration.from_secs(30)) end)')


def plain(text):
    return re.sub(r"\x1b\[[0-9;]*m", "", text)


@pytest.mark.story(*STORY, ac=1)
def test_a_green_test_file_ends_with_n_passed_and_exits_0(sandbox):
    """A file named `*.test.lua` or `*.spec.lua` that uses `lib:test` ends with `N passed` (green) ..."""
    for name in ("g.test.lua", "g.spec.lua"):
        sandbox.write(name, GOOD)
        res = sandbox.run(name, "--allow", "lib:test")
        assert res.returncode == 0, res
        assert plain(res.stdout).rstrip().splitlines()[-1] == "2 passed", res


@pytest.mark.story(*STORY, ac=1)
def test_a_red_test_file_ends_with_n_passed_m_failed_and_exits_1(sandbox):
    """...or `N passed, M failed` (red), and the process exits 1 when any test failed."""
    sandbox.write("b.test.lua", BAD)
    res = sandbox.run("b.test.lua", "--allow", "lib:test")
    assert res.returncode == 1, res
    assert plain(res.stdout).rstrip().splitlines()[-1] == "1 passed, 1 failed", res
    assert "broken" in res.stdout  # the failing test is named


@pytest.mark.story(*STORY, ac=2)
def test_several_test_files_print_one_line_each_and_a_total(sandbox):
    """Several test files print one line each (`✓ path (N passed)` or `✗ path (N passed, M failed)`) and a total."""
    sandbox.write("g.test.lua", GOOD)
    sandbox.write("b.test.lua", BAD)
    res = sandbox.run("g.test.lua", "b.test.lua", "--allow", "lib:test")
    lines = plain(res.stdout).splitlines()
    assert res.returncode == 1, res
    assert "✓ g.test.lua (2 passed)" in lines and "✗ b.test.lua (1 passed, 1 failed)" in lines, res
    assert lines[-1] == "3 passed, 1 failed", res


@pytest.mark.story(*STORY, ac=3)
def test_a_test_that_does_not_end_is_reported_as_timed_out_and_exits_124(sandbox):
    """A test that does not end within 60 seconds (`NEOC_TEST_TIMEOUT_SECS` changes the limit) is reported by name as `timed out after <n>s` and the process exits 124."""
    sandbox.write("s.test.lua", SLOW)
    res = sandbox.run("s.test.lua", "--allow", "lib:test,std:time", env={"NEOC_TEST_TIMEOUT_SECS": "1"})
    assert res.returncode == 124, res
    out = plain(res.stdout)
    assert "slowpoke" in out and "timed out after 1s" in out, res


@pytest.mark.story(*STORY, ac=4)
def test_a_file_with_any_other_name_is_run_but_not_summarised_and_does_not_fail_the_run(sandbox):
    """A file with any other name is run but not summarised, and a failing test in it does not fail the run."""
    sandbox.write("checks.lua", BAD)
    res = sandbox.run("checks.lua", "--allow", "lib:test")
    assert res.returncode == 0, res
    out = plain(res.stdout)
    assert "broken" in out  # it ran
    assert "passed" not in out and "failed" not in out  # no summary


@pytest.mark.story(*STORY, ac=5)
def test_the_test_file_needs_lib_test_allowed_and_the_luau_lib_template_allows_it(sandbox):
    """The test file needs `lib:test` allowed, like any module; the `luau-lib` template allows it in its `neoc.json`."""
    sandbox.write("g.test.lua", GOOD)
    res = sandbox.run("g.test.lua")
    assert res.returncode == 1 and 'permission denied for module "lib:test"' in res.output, res
    assert sandbox.neoc("init", "lib", "--kind", "luau-lib").returncode == 0
    ok = sandbox.run("lib.test.lua", cwd=sandbox.work / "lib")
    assert ok.returncode == 0 and "passed" in plain(ok.stdout), ok


@pytest.mark.story(*STORY, ac=6)
def test_the_summary_uses_colour_codes_whether_or_not_the_output_is_a_terminal(sandbox):
    """The summary uses colour codes whether or not the output is a terminal."""
    sandbox.write("g.test.lua", GOOD)
    sandbox.write("b.test.lua", BAD)
    green = sandbox.run("g.test.lua", "--allow", "lib:test")  # stdout is a pipe here
    red = sandbox.run("b.test.lua", "--allow", "lib:test")
    assert "\x1b[32m2 passed\x1b[0m" in green.stdout
    assert "\x1b[31m1 passed, 1 failed\x1b[0m" in red.stdout

"""Story 001: Run a script with only the modules it was allowed.

The scenarios are crates/neoc/features/001-run-with-only-allowed-modules.feature. Only what needs a terminal stays
here, until the features have a pseudo-terminal step.
"""
import pytest

from harness.runner import PROMPT_END, finish

STORY = ("neoc", "001")


@pytest.mark.story(*STORY, ac=1)
@pytest.mark.pty
def test_a_script_with_no_require_never_stops_to_ask_at_a_terminal(sandbox):
    """A script that uses only Luau and no `require` runs with no prompt, also at a terminal."""
    sandbox.write("main.luau", 'local t = {} for i = 1, 3 do t[#t + 1] = i * 2 end print(table.concat(t, ","))')
    child = sandbox.spawn("run", "main.luau")
    text, status = finish(child)
    assert PROMPT_END not in text and "2,4,6" in text and status == 0

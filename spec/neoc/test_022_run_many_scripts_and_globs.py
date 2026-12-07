"""Story 022: Run a script by naming it (several scripts and globs in one `run` are retired by decision 037)."""
import pytest

STORY = ("neoc", "022")

ARGS = 'print("ran", table.concat(_NEOC_ARGS or {}, "|"))'


@pytest.mark.story(*STORY, ac=1)
def test_a_script_named_first_runs_as_neoc_run_does(sandbox):
    """`neoc main.luau a b`, whose first argument is neither a subcommand nor a flag and names a script (an existing file, or a name ending in `.luau` or `.lua`), runs the file as `neoc run main.luau a b` does, as Lute's command line takes `lute main.luau a b`: every argument after the file is the script's own, flags and further paths included. A subcommand or a flag named first keeps its meaning, and any other first word (`neoc bogus`, a removed command such as `build`) stays an unknown subcommand with status 2, as [story 024](024-rely-on-exit-status.md) requires."""
    sandbox.write("main.luau", ARGS)
    bare = sandbox.neoc("main.luau", "a", "--allow", "other.luau")
    run = sandbox.run("main.luau", "a", "--allow", "other.luau")
    assert bare.returncode == run.returncode == 0, (bare, run)
    assert bare.stdout == run.stdout == "ran\ta|--allow|other.luau\n", (bare, run)
    unknown = sandbox.neoc("bogus")
    assert unknown.returncode == 2, unknown


@pytest.mark.story(*STORY, ac=2)
def test_a_second_path_after_the_script_is_the_scripts_argument(sandbox):
    """`neoc run` takes one script (a file, a folder or an archive): a second path after it is the script's argument, and a pattern (`tests/*.luau`) is a path like any other, not expanded by neoc."""
    sandbox.write("a.luau", ARGS)
    sandbox.write("b.luau", 'print("b ran")')
    res = sandbox.run("a.luau", "b.luau", "t/*.luau")
    assert res.returncode == 0 and res.stdout == "ran\tb.luau|t/*.luau\n", res  # b.luau did not run
    sandbox.write("t/x.luau", 'print("x ran")')
    pattern = sandbox.run("t/*.luau")  # no shell: the pattern reaches neoc as typed, and names no file
    assert pattern.returncode != 0 and "x ran" not in pattern.stdout, pattern

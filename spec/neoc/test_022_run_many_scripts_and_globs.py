"""Story 022: Run many scripts and globs in one command."""
import pytest

from harness.runner import PROMPT_END, answer_prompt, finish, flat

STORY = ("neoc", "022")


def say(sandbox, *names):
    for name in names:
        sandbox.write(name, 'print("%s")' % name.rsplit("/", 1)[-1].split(".")[0])


@pytest.mark.story(*STORY, ac=1)
def test_scripts_run_in_the_order_given_each_in_a_fresh_engine(sandbox):
    """`neoc run a.lua b.lua` runs the scripts in the order given, each in a fresh engine: globals and `package.loaded` are not shared between scripts."""
    sandbox.write("first.luau", 'SHARED = "set by first"\npackage.loaded.shared_thing = "loaded by first"\nprint("first")')
    sandbox.write("second.luau", 'print("second", SHARED, package.loaded.shared_thing)')
    res = sandbox.run("second.luau", "first.luau", "second.luau")
    assert res.returncode == 0, res
    assert res.stdout.splitlines() == ["second\tnil\tnil", "first", "second\tnil\tnil"], res


@pytest.mark.story(*STORY, ac=2)
def test_a_glob_is_expanded_by_neoc_sorted_by_name(sandbox):
    """An argument containing `*`, `?` or `[` is a glob, expanded by neoc itself (so it works quoted, and on shells that do not expand) and sorted by file name."""
    say(sandbox, "t/c.luau", "t/a.luau", "t/b.luau", "t/d1.luau", "t/d2.luau")
    star = sandbox.run("t/*.luau")  # no shell: the pattern reaches neoc as typed
    assert star.returncode == 0 and star.stdout.split() == ["a", "b", "c", "d1", "d2"], star
    assert sandbox.run("t/?.luau").stdout.split() == ["a", "b", "c"]
    assert sandbox.run("t/[ab].luau").stdout.split() == ["a", "b"]
    assert sandbox.run("t/d[12].luau").stdout.split() == ["d1", "d2"]


@pytest.mark.story(*STORY, ac=2)
def test_double_star_matches_through_folders(sandbox):
    """...`**` matches through folders."""
    say(sandbox, "t/a.luau", "t/sub/b.luau", "t/sub/deep/c.luau", "t/other/x.txt")
    res = sandbox.run("t/**/*.luau")
    assert res.returncode == 0 and sorted(res.stdout.split()) == ["a", "b", "c"], res


@pytest.mark.story(*STORY, ac=2)
def test_a_single_star_does_not_go_through_folders(sandbox):
    """...(only `**` matches through folders, so `t/*.luau` does not reach `t/sub/`)."""
    say(sandbox, "t/a.luau", "t/sub/b.luau")
    assert sandbox.run("t/*.luau").stdout.split() == ["a"]


@pytest.mark.story(*STORY, ac=3)
def test_a_glob_that_matches_nothing_is_an_error_with_status_1(sandbox):
    """A glob that matches nothing is an error `no matches for pattern: <pattern>` with status 1; nothing is silently ignored."""
    say(sandbox, "a.luau")
    res = sandbox.run("a.luau", "nomatch*.luau")
    assert res.returncode == 1 and "error: no matches for pattern: nomatch*.luau" in res.stderr, res


@pytest.mark.story(*STORY, ac=4)
def test_permissions_are_shared_by_the_whole_command(sandbox):
    """Permissions are shared by the whole command: a module asked about once is not asked about again by the next script, and an allow once answer holds for all of them."""
    sandbox.write("one.luau", 'require("std:fs")\nprint("one" .. " ok")')
    sandbox.write("two.luau", 'require("std:fs")\nprint("two" .. " ok")')
    child = sandbox.spawn("run", "one.luau", "two.luau")
    answer_prompt(child, "o")
    text, status = finish(child)  # a second prompt would stall until the timeout
    assert PROMPT_END not in text and status == 0 and "one ok" in text and "two ok" in text
    # a refusal holds as well
    child = sandbox.spawn("run", "one.luau", "two.luau")
    answer_prompt(child, "n")
    text, status = finish(child)
    assert status == 1 and "one ok" not in text and "two ok" not in text


@pytest.mark.story(*STORY, ac=5)
def test_the_first_failing_script_ends_the_command_with_status_1(sandbox):
    """The first script that fails ends the command with status 1; later scripts do not run."""
    say(sandbox, "a.luau", "c.luau")
    sandbox.write("b.luau", 'error("b fails")')
    res = sandbox.run("a.luau", "b.luau", "c.luau")
    assert res.returncode == 1 and res.stdout.split() == ["a"] and "b fails" in res.stderr, res


@pytest.mark.story(*STORY, ac=6)
def test_a_neoc_path_anywhere_stops_the_command_before_any_script_runs(sandbox):
    """A `.neoc` path anywhere in the list stops the command before any script runs."""
    say(sandbox, "a.luau")
    sandbox.write("x.neoc", "")
    for order in (["a.luau", "x.neoc"], ["x.neoc", "a.luau"]):
        res = sandbox.run(*order)
        assert res.returncode == 1 and res.stdout == "" and "runs Lua (`.lua`) scripts only" in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=7)
def test_a_single_folder_or_archive_is_a_package_but_with_several_paths_each_must_be_a_script(sandbox):
    """A single path that is a folder or an archive is run as a package; with several paths each must be a script file."""
    sandbox.write("pkg/main.luau", 'print("package")')
    say(sandbox, "a.luau")
    zipped = sandbox.make_zip("app.zip", {"main.luau": 'print("zipped")'})
    assert sandbox.run("pkg").stdout.strip() == "package"
    assert sandbox.run(zipped).stdout.strip() == "zipped"
    for paths in (["pkg", "a.luau"], ["a.luau", "pkg"], [zipped, "a.luau"]):
        res = sandbox.run(*paths)
        assert res.returncode == 1 and "package" not in res.stdout and "zipped" not in res.stdout, (paths, res)

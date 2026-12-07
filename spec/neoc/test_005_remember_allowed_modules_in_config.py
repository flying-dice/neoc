"""Story 005: Remember allowed modules in neoc.json."""
import json

import pytest

from harness.runner import PROMPT_END, answer_prompt, finish

STORY = ("neoc", "005")

PROBE = ('local out = {}\nfor _, m in ipairs({"@neoc/http", "@neoc/json", "@neoc/fs"}) do\n'
         '  out[#out + 1] = tostring((pcall(require, m)))\nend\nprint(table.concat(out, " "))')
FS = 'require("@neoc/fs")\nprint("RA" .. "N")'


@pytest.mark.story(*STORY, ac=1)
def test_neoc_json_allow_allows_a_module_with_no_prompt_and_no_flag(sandbox):
    """`neoc.json` with `{ "allow": ["@neoc/http"] }` allows `@neoc/http` with no prompt and no flag."""
    sandbox.write("neoc.json", '{ "allow": ["@neoc/http"] }')
    sandbox.write("main.luau", 'require("@neoc/http")\nprint("RA" .. "N")')
    child = sandbox.spawn("run", "main.luau")  # at a terminal: still no prompt
    text, status = finish(child)
    assert PROMPT_END not in text and "RAN" in text and status == 0
    assert sandbox.run("main.luau").returncode == 0


@pytest.mark.story(*STORY, ac=2)
def test_the_nearest_neoc_json_from_the_working_directory_upward_is_used(sandbox):
    """neoc looks for `neoc.json` in the current directory and then in each directory above it, and uses the nearest."""
    sandbox.write("neoc.json", '{ "allow": ["@neoc/fs", "@neoc/http"] }')
    sandbox.write("a/b/main.luau", PROBE)
    # nothing nearer: the one two levels up is used
    assert sandbox.run("main.luau", cwd=sandbox.work / "a" / "b").stdout.split() == ["true", "false", "true"]
    # a nearer file wins outright (it does not merge with the farther one)
    sandbox.write("a/neoc.json", '{ "allow": ["@neoc/json"] }')
    assert sandbox.run("main.luau", cwd=sandbox.work / "a" / "b").stdout.split() == ["false", "true", "false"]
    # the search starts from the working directory, not from the script's folder
    assert sandbox.run("a/b/main.luau").stdout.split() == ["true", "false", "true"]


@pytest.mark.story(*STORY, ac=3)
def test_allow_always_updates_the_file_it_found(sandbox):
    """Allow always updates the file it found..."""
    sandbox.write("neoc.json", '{ "allow": ["@neoc/json"] }')
    sandbox.write("sub/main.luau", FS)
    child = sandbox.spawn("run", "main.luau", cwd=sandbox.work / "sub")
    answer_prompt(child, "a")
    assert finish(child)[1] == 0
    assert json.loads(sandbox.read("neoc.json")) == {"allow": ["@neoc/fs", "@neoc/json"]}
    assert not (sandbox.work / "sub" / "neoc.json").exists()


@pytest.mark.story(*STORY, ac=3)
def test_allow_always_creates_neoc_json_in_the_working_directory_when_there_is_none(sandbox):
    """...or creates `neoc.json` in the current directory when there is none."""
    sandbox.write("sub/main.luau", FS)
    child = sandbox.spawn("run", "main.luau", cwd=sandbox.work / "sub")
    answer_prompt(child, "a")
    assert finish(child)[1] == 0
    assert json.loads(sandbox.read("sub/neoc.json")) == {"allow": ["@neoc/fs"]}
    assert not (sandbox.work / "neoc.json").exists()


@pytest.mark.story(*STORY, ac=4)
def test_rewriting_keeps_other_keys_in_place_and_allow_sorted_one_per_line(sandbox):
    """Rewriting keeps the file's other keys exactly as written and in place, and keeps `allow` sorted, one module per line."""
    sandbox.write("neoc.json", '{\n  "name": "demo",\n  "allow": ["@neoc/time", "@neoc/json"],\n'
                               '  "extra": { "keep": [1, 2, {"deep": true}], "me": null },\n  "last": 7\n}\n')
    sandbox.write("main.luau", FS)
    child = sandbox.spawn("run", "main.luau")
    answer_prompt(child, "a")
    assert finish(child)[1] == 0
    text = sandbox.read("neoc.json")
    data = json.loads(text, object_pairs_hook=lambda pairs: pairs)
    assert [k for k, _ in data] == ["name", "allow", "extra", "last"]  # other keys keep their place
    values = dict(data)
    assert values["name"] == "demo" and values["last"] == 7
    assert values["extra"] == [("keep", [1, 2, [("deep", True)]]), ("me", None)]
    assert values["allow"] == ["@neoc/fs", "@neoc/json", "@neoc/time"]  # sorted
    for module in ("@neoc/json", "@neoc/fs", "@neoc/time"):  # one module per line
        assert sum(1 for line in text.splitlines() if module in line) == 1
        assert [line for line in text.splitlines() if module in line][0].strip().strip(",") == '"%s"' % module


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.parametrize("content", ["{ not json", "[]", '{ "allow": "@neoc/json" }', '{ "allow": ["@neoc/json", 3] }',
                                     '{ "allow": {"a": 1} }'],
                         ids=["syntax", "not-an-object", "allow-string", "allow-number-item", "allow-object"])
def test_an_invalid_neoc_json_stops_the_run_naming_the_file(sandbox, content):
    """A `neoc.json` that is not valid JSON, or whose `allow` is not an array of strings, stops the run with an error that names the file."""
    sandbox.write("neoc.json", content)
    res = sandbox.script('print("started")')
    assert res.returncode == 1 and "started" not in res.stdout, res
    assert "neoc.json" in res.stderr
    assert "neoc::E0006" in res.stderr  # configuration failure (story 017)


@pytest.mark.story(*STORY, ac=6)
def test_an_unknown_namespaced_name_in_the_file_names_the_file_and_the_closest_names(sandbox):
    """A namespaced module name in the file that does not exist is an error that names the file and lists the closest names."""
    sandbox.write("neoc.json", '{ "allow": ["@neoc/jsn"] }')
    res = sandbox.script('print("started")')
    assert res.returncode == 1 and "started" not in res.stdout, res
    assert "neoc.json" in res.stderr and "@neoc/jsn" in res.stderr
    assert 'did you mean "@neoc/json"' in res.flat_stderr


@pytest.mark.story(*STORY, ac=7)
@pytest.mark.native
def test_a_native_library_is_allowed_by_its_bare_name(sandbox, native_libs):
    """A native library is allowed by its bare name (`"allow": ["my_lib"]`)."""
    sandbox.put_native(native_libs.good)
    sandbox.write("main.luau", 'print(require("hello_native").add(1, 2))')
    assert sandbox.run("main.luau").returncode == 1
    sandbox.write("neoc.json", '{ "allow": ["hello_native"] }')
    res = sandbox.run("main.luau")
    assert res.returncode == 0 and res.stdout.strip() == "3", res

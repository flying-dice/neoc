"""Story 014: Ship an app as one bundle file."""
import json
import re

import pytest

from harness import native as nat

STORY = ("neoc", "014")

APP = {
    "main.luau": 'local h = require("helper")\nlocal d = require("lib.deep")\nprint(h, d)',
    "helper.luau": 'print("helper runs")\nreturn "H"',
    "lib/deep.luau": 'return require("helper") .. "D"',
}


def build(sandbox, files=None, entry="main.luau", out="app.luau"):
    sandbox.write_all(files or APP)
    return sandbox.neoc("bundle", entry, "-o", out)


def header(text):
    match = re.match(r"--\[\[neoc-bundle 1\n(.*?)\n\]\]", text, re.S)
    assert match, text[:200]
    return json.loads(match.group(1))


def elsewhere(sandbox):
    """A folder with nothing around it: no neoc.json above it, no neighbours."""
    target = sandbox.root / "elsewhere"
    target.mkdir(exist_ok=True)
    return target


@pytest.mark.story(*STORY, ac=1)
def test_bundle_writes_one_file_with_the_script_and_every_literally_required_file(sandbox):
    """`neoc bundle main.luau -o app.luau` writes one `.luau` file that holds the script and every Luau file it requires by a literal `require("name")`, found through `package.path`, and prints `built app.luau`."""
    res = build(sandbox)
    assert res.returncode == 0 and res.stdout.strip() == "built app.luau", res
    text = sandbox.read("app.luau")
    assert 'print("helper runs")' in text and 'return require("helper") .. "D"' in text and 'print(h, d)' in text


@pytest.mark.story(*STORY, ac=2)
def test_the_bundle_runs_alone_and_each_file_runs_once(sandbox):
    """`neoc run app.luau` runs the bundle with no `LUA_PATH` and no neighbouring files, and each bundled file runs once however often it is required."""
    assert build(sandbox).returncode == 0
    alone = elsewhere(sandbox)
    (alone / "app.luau").write_text(sandbox.read("app.luau"))
    res = sandbox.run("app.luau", cwd=alone)
    assert res.returncode == 0 and res.stdout.splitlines() == ["helper runs", "H\tHD"], res  # helper once, though required twice


@pytest.mark.story(*STORY, ac=3)
def test_requires_of_builtin_modules_inside_a_bundle_are_checked(sandbox):
    """`std:`, `lib:`, `vnd:` and native requires inside a bundle go to the loaders as always, and are checked against the allowed modules."""
    sandbox.write("main.luau", 'print((pcall(require, "lib:json")))\nprint((pcall(require, "std:fs")))')
    assert sandbox.neoc("bundle", "main.luau", "-o", "app.luau").returncode == 0
    alone = elsewhere(sandbox)
    (alone / "app.luau").write_text(sandbox.read("app.luau"))
    assert sandbox.run("app.luau", cwd=alone).stdout.split() == ["false", "false"]
    assert sandbox.run("app.luau", "--allow", "lib:json", cwd=alone).stdout.split() == ["true", "false"]


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.native
def test_a_native_require_inside_a_bundle_is_checked_and_loaded_from_disk(sandbox, native_libs):
    """...and native requires inside a bundle go to the loaders as always."""
    alone = elsewhere(sandbox)
    sandbox.put_native(native_libs.good, folder=str(alone))
    sandbox.write("main.luau", 'print(require("hello_native").add(3, 4))')
    assert sandbox.neoc("bundle", "main.luau", "-o", str(alone / "app.luau")).returncode == 0
    denied = sandbox.run("app.luau", cwd=alone)
    assert denied.returncode == 1 and "permission denied" in denied.output, denied
    ok = sandbox.run("app.luau", "--allow", "hello_native", cwd=alone)
    assert ok.returncode == 0 and ok.stdout.strip() == "7", ok


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_no_native_library_is_ever_written_into_a_bundle(sandbox, native_libs):
    """No native library is ever written into a bundle."""
    sandbox.put_native(native_libs.good)
    sandbox.write("main.luau", 'print(require("hello_native").add(3, 4))')
    sandbox.write("neoc.json", '{ "allow": ["hello_native"] }')
    res = sandbox.neoc("bundle", "main.luau", "-o", "app.luau")
    assert res.returncode == 0, res
    data = (sandbox.work / "app.luau").read_bytes()
    lib = native_libs.good.read_bytes()
    assert len(data) < 4096 < len(lib) and lib[:64] not in data


@pytest.mark.story(*STORY, ac=5)
def test_the_header_carries_neoc_json_allow_and_neocloud_json_without_main_or_entry(sandbox):
    """The bundle's header comment carries the project's manifest: `neoc.json`'s `allow`, and the contents of a `neocloud.json` beside the script (without `main` or `entry`)."""
    sandbox.write("neoc.json", '{ "allow": ["std:time", "lib:json"] }')
    sandbox.write("neocloud.json", json.dumps({"name": "demo", "version": "1.0.0", "main": "main.luau", "entry": "main.luau",
                                               "apis": ["kv"], "cron": [{"every": "1m"}]}))
    assert build(sandbox).returncode == 0
    head = header(sandbox.read("app.luau"))
    assert sorted(head["allow"]) == ["lib:json", "std:time"]
    assert head["name"] == "demo" and head["version"] == "1.0.0" and head["apis"] == ["kv"] and head["cron"] == [{"every": "1m"}]
    assert "main" not in head and "entry" not in head


@pytest.mark.story(*STORY, ac=6)
def test_the_header_is_information_for_a_host_and_grants_nothing_to_neoc_run(sandbox):
    """The header is information for a host such as NeoCloud: `neoc run app.luau` takes its permissions from flags, the nearest `neoc.json` and the prompt, as for any script."""
    sandbox.write("neoc.json", '{ "allow": ["std:time"] }')
    sandbox.write("main.luau", 'require("std:time")\nprint("RA" .. "N")')
    assert sandbox.neoc("bundle", "main.luau", "-o", "app.luau").returncode == 0
    assert "std:time" in header(sandbox.read("app.luau"))["allow"]
    alone = elsewhere(sandbox)
    (alone / "app.luau").write_text(sandbox.read("app.luau"))
    refused = sandbox.run("app.luau", cwd=alone)  # the header says std:time; no flag and no neoc.json says it
    assert refused.returncode == 1 and "RAN" not in refused.stdout and "permission denied" in refused.output, refused
    assert sandbox.run("app.luau", "--allow", "std:time", cwd=alone).returncode == 0
    assert sandbox.run("app.luau").returncode == 0  # where a nearest neoc.json allows it


@pytest.mark.story(*STORY, ac=7)
def test_a_missing_entry_stops_the_bundle_step_naming_it(sandbox):
    """A missing entry ... stops the bundle step with an error that names the file."""
    res = sandbox.neoc("bundle", "nothere.luau", "-o", "x.luau")
    assert res.returncode == 1 and "nothere.luau" in res.stderr and not (sandbox.work / "x.luau").exists(), res


@pytest.mark.story(*STORY, ac=7)
def test_a_required_file_that_is_not_utf8_stops_the_bundle_step_naming_it(sandbox):
    """...or a required file that is not UTF-8 text, stops the bundle step with an error that names the file."""
    sandbox.write("main.luau", 'require("binary")')
    sandbox.write("binary.luau", b"\xff\xfe\x00\x01")
    res = sandbox.neoc("bundle", "main.luau", "-o", "x.luau")
    assert res.returncode == 1 and "binary.luau" in res.stderr and "UTF-8" in res.stderr, res


@pytest.mark.story(*STORY, ac=8)
def test_a_computed_require_is_not_bundled_and_the_bundle_step_says_so(sandbox):
    """A Luau file required in a way that is not a literal name (a computed name) is not in the bundle, and the bundle step says so."""
    sandbox.write("main.luau", 'local kind = "he" .. "lper"\n-- require("in_a_comment")\nlocal h = require("mod_" .. kind)\nlocal ok = require("helper")')
    sandbox.write("mod_helper.luau", 'return "computed target"')
    sandbox.write("helper.luau", 'return "literal target"')
    res = sandbox.neoc("bundle", "main.luau", "-o", "app.luau")
    assert res.returncode == 0, res
    assert "warning: main.luau:3: require with a computed name" in res.stderr
    assert "main.luau:2" not in res.stderr  # a require in a comment is not warned about
    text = sandbox.read("app.luau")
    assert "computed target" not in text and "literal target" in text


@pytest.mark.story(*STORY, ac=8)
def test_a_path_assigned_at_run_time_is_not_bundled_and_the_bundle_step_says_so(sandbox):
    """...(a path assigned at run time) is not in the bundle, and the bundle step says so."""
    sandbox.write("main.luau", 'package.path = "./extra/?.luau;" .. package.path\nlocal m = require("only_there")')
    sandbox.write("extra/only_there.luau", 'return "found only through the assigned path"')
    res = sandbox.neoc("bundle", "main.luau", "-o", "app.luau")
    assert res.returncode == 0, res
    assert "only through the assigned path" not in sandbox.read("app.luau")
    assert "package.path" in res.stderr and "warning" in res.stderr

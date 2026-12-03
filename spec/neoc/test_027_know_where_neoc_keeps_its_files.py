"""Story 027: Know where neoc keeps what is mine."""
import hashlib
import os

import pytest

from harness import native as nat
from harness import target
from harness.runner import answer_prompt, finish, flat, squash

STORY = ("neoc", "027")


def native_package(sandbox, libs, name="pkg.zip"):
    ext = nat.EXT
    return sandbox.make_zip(name, {"main.luau": 'print(require("hello_native").add(1, 2))', "hello_native." + ext: libs.good.read_bytes()})


def tree(root):
    return sorted(str(p.relative_to(root)) for p in root.rglob("*"))


@pytest.mark.story(*STORY, ac=1)
@pytest.mark.native
@pytest.mark.parametrize("where", ["home", "xdg"])
def test_native_libraries_are_kept_under_the_cache_folder_by_hash(sandbox, native_libs, where):
    """Native libraries from packages and executables are kept at `$XDG_CACHE_HOME/neoc/native/<sha256>/`, else `~/.cache/neoc/native/<sha256>/`."""
    archive = native_package(sandbox, native_libs)
    env = {}
    base = sandbox.home / ".cache"
    if where == "xdg":
        base = sandbox.root / "xdg"
        env = {"XDG_CACHE_HOME": str(base)}
    res = sandbox.run(archive, "--allow", "hello_native", env=env)
    assert res.returncode == 0 and res.stdout.strip() == "3", res
    digest = hashlib.sha256(native_libs.good.read_bytes()).hexdigest()
    assert (base / "neoc" / "native" / digest / ("hello_native." + nat.EXT)).is_file()
    # an executable keeps its library in the same place
    sandbox.write("app/main.luau", 'print(require("hello_native").add(1, 1))')
    sandbox.write("app/neoc.json", '{ "allow": ["hello_native"] }')
    sandbox.put_native(native_libs.good, folder="app")
    assert sandbox.neoc("compile", "app").returncode == 0
    other = sandbox.root / "other-cache"
    run = sandbox.neoc(exe=sandbox.work / "app" / "app", cwd=sandbox.root, env={"XDG_CACHE_HOME": str(other)})
    assert run.returncode == 0 and (other / "neoc" / "native" / digest).is_dir(), run


@pytest.mark.story(*STORY, ac=2)
@pytest.mark.parametrize("where", ["home", "xdg"])
def test_trust_answers_are_kept_under_the_config_folder_by_hash(sandbox, where):
    """Trust answers for archives are kept at `$XDG_CONFIG_HOME/neoc/trust/<sha256>.json`, else `~/.config/neoc/trust/<sha256>.json`."""
    archive = sandbox.make_zip("app.zip", {"main.luau": 'require("std:fs")\nprint("RA" .. "N")'})
    base = sandbox.home / ".config"
    env = {}
    if where == "xdg":
        base = sandbox.root / "xdgc"
        env = {"XDG_CONFIG_HOME": str(base)}
    child = sandbox.spawn("run", archive, env=env)
    answer_prompt(child, "a")
    assert finish(child)[1] == 0
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    assert (base / "neoc" / "trust" / ("%s.json" % digest)).is_file()


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.native
def test_an_empty_xdg_variable_counts_as_not_set(sandbox, native_libs):
    """An XDG variable that is set but empty counts as not set."""
    archive = native_package(sandbox, native_libs)
    res = sandbox.run(archive, "--allow", "hello_native", env={"XDG_CACHE_HOME": ""})
    assert res.returncode == 0 and (sandbox.home / ".cache" / "neoc" / "native").is_dir(), res
    trusted = sandbox.make_zip("t.zip", {"main.luau": 'require("std:fs")'})
    child = sandbox.spawn("run", trusted, env={"XDG_CONFIG_HOME": ""})
    answer_prompt(child, "a")
    finish(child)
    assert list((sandbox.home / ".config" / "neoc" / "trust").glob("*.json"))


@pytest.mark.story(*STORY, ac=4)
def test_with_neither_the_xdg_variable_nor_home_neoc_stops_saying_what_to_set(sandbox):
    """With neither the XDG variable nor `HOME`, neoc stops with `cannot tell where to keep neoc's files: set HOME or <variable>`."""
    archive = sandbox.make_zip("app.zip", {"main.luau": 'print("RA" .. "N")'})
    res = sandbox.run(archive, env={"HOME": None})
    assert res.returncode == 1 and "RAN" not in res.stdout, res
    assert "cannot tell where to keep neoc's files: set HOME or XDG_CONFIG_HOME" in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_the_cache_variable_is_named_when_the_cache_is_what_is_needed(sandbox, native_libs):
    """...`set HOME or <variable>` (the cache folder's variable for a compiled executable that carries a library)."""
    sandbox.write_all({"main.luau": 'print(require("hello_native").add(1, 2))', "neoc.json": '{ "allow": ["hello_native"] }'}, base="app")
    sandbox.put_native(native_libs.good, folder="app")
    assert sandbox.neoc("compile", "app").returncode == 0
    res = sandbox.neoc(exe=sandbox.work / "app" / "app", cwd=sandbox.root, env={"HOME": None})
    assert res.returncode == 1 and "set HOME or XDG_CACHE_HOME" in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.native
def test_a_library_is_written_once_per_hash_and_never_overwritten(sandbox, native_libs):
    """A library is written once per content hash and never overwritten, written beside its final name and renamed so that two runs at once never see half a file."""
    archive = native_package(sandbox, native_libs)
    assert sandbox.run(archive, "--allow", "hello_native").returncode == 0
    folder = next((sandbox.cache_dir / "native").iterdir())
    target = folder / ("hello_native." + nat.EXT)
    before = target.stat().st_mtime_ns
    original = target.read_bytes()
    assert sandbox.run(archive, "--allow", "hello_native").returncode == 0
    assert target.stat().st_mtime_ns == before  # written once
    assert [p.name for p in folder.iterdir()] == [target.name]  # no half-written leftovers beside it
    target.write_bytes(b"tampered")  # a file already there under the hash is never overwritten
    sandbox.run(archive, "--allow", "hello_native")
    assert target.read_bytes() == b"tampered"
    target.write_bytes(original)


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.native
def test_two_runs_at_once_never_see_half_a_file(sandbox, native_libs):
    """...renamed so that two runs at once never see half a file."""
    import subprocess
    import sys
    if target.is_docker() and sys.platform == "darwin":
        pytest.skip("docker target on Docker Desktop for Mac: six containers sharing one bind-mounted cache do not see each other's "
                    "renames atomically (the share's cache, not neoc); it runs on Linux hosts and in the local target")
    archive = native_package(sandbox, native_libs)
    procs = [subprocess.Popen([str(sandbox.neoc_bin), "run", str(archive), "--allow", "hello_native"], cwd=str(sandbox.work),
                              env=sandbox.env(), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              universal_newlines=True) for _ in range(6)]
    outs = [p.communicate(timeout=120) for p in procs]
    assert [p.returncode for p in procs] == [0] * 6, outs
    assert all(o[0].strip() == "3" for o in outs), outs


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.native
def test_deleting_the_cache_is_safe(sandbox, native_libs):
    """Deleting the cache is safe: libraries are extracted again at the next start."""
    import shutil
    archive = native_package(sandbox, native_libs)
    assert sandbox.run(archive, "--allow", "hello_native").returncode == 0
    shutil.rmtree(str(sandbox.cache_dir))
    res = sandbox.run(archive, "--allow", "hello_native")
    assert res.returncode == 0 and res.stdout.strip() == "3" and (sandbox.cache_dir / "native").is_dir(), res


@pytest.mark.story(*STORY, ac=6)
def test_deleting_a_trust_file_is_safe_and_the_archive_asks_again(sandbox):
    """Deleting a trust file is safe: the archive asks again."""
    archive = sandbox.make_zip("app.zip", {"main.luau": 'require("std:fs")\nprint("RA" .. "N")'})
    child = sandbox.spawn("run", archive)
    answer_prompt(child, "a")
    assert finish(child)[1] == 0
    assert sandbox.run(archive).returncode == 0
    for f in sandbox.trust_dir.glob("*.json"):
        f.unlink()
    child = sandbox.spawn("run", archive)
    prompt = answer_prompt(child, "n")
    finish(child)
    assert "neoc wants to load std:fs" in prompt


@pytest.mark.story(*STORY, ac=7)
@pytest.mark.native
def test_apart_from_those_two_folders_neoc_writes_only_what_was_asked(sandbox, native_libs):
    """Apart from these two folders, neoc writes only what the person asked for: `neoc.json` on allow always, the files of `init`, the output of `bundle` and `compile`."""
    sandbox.write("a.luau", 'require("lib:json")\nprint("a")')
    sandbox.write("neoc.json", '{ "allow": ["lib:json"] }')
    sandbox.write("main.luau", 'print("main")')
    archive = native_package(sandbox, native_libs)
    before = (tree(sandbox.work), tree(sandbox.home))
    assert sandbox.run("a.luau").returncode == 0
    assert sandbox.eval('print(1)').returncode == 0
    assert sandbox.run("a.luau", "nomatch*").returncode == 1  # a failure writes nothing either
    assert sandbox.run(archive, "--allow", "hello_native").returncode == 0
    after_work, after_home = tree(sandbox.work), tree(sandbox.home)
    assert after_work == before[0]  # nothing in the working directory
    new_home = [p for p in after_home if p not in before[1]]
    assert new_home and all(p.startswith((".cache", ".config")) for p in new_home), new_home  # only the two folders
    # the commands that write say so: one output file each
    assert sandbox.neoc("bundle", "main.luau", "-o", "out.luau").returncode == 0
    assert [p for p in tree(sandbox.work) if p not in before[0]] == ["out.luau"]
    assert sandbox.neoc("init", "proj", "--kind", "app").returncode == 0

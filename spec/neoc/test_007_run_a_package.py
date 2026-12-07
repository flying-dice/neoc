"""Story 007: Run an app from a folder, a zip or a tar.gz."""
import hashlib
import io
import json
import tarfile
import zipfile

import pytest

from harness.runner import answer_prompt, finish, flat, squash

STORY = ("neoc", "007")

MAIN = 'print("package ran")'


def trust_files(sandbox):
    return sorted(sandbox.trust_dir.glob("*.json")) if sandbox.trust_dir.exists() else []


@pytest.mark.story(*STORY, ac=1)
def test_run_a_folder_runs_main_luau(sandbox):
    """`neoc run <dir>` runs the folder's entry: `main.luau`..."""
    sandbox.write("pkg/main.luau", MAIN)
    res = sandbox.run("pkg")
    assert res.returncode == 0 and res.stdout.strip() == "package ran", res


@pytest.mark.story(*STORY, ac=1)
@pytest.mark.parametrize("key", ["main", "entry"])
def test_run_a_folder_runs_the_main_or_entry_named_in_neoc_json(sandbox, key):
    """...or the `"main"` (or `"entry"`) named in its `neoc.json`."""
    sandbox.write("pkg/neoc.json", json.dumps({key: "start.luau"}))
    sandbox.write("pkg/start.luau", 'print("started by %s")' % key)
    sandbox.write("pkg/main.luau", 'print("wrong entry")')
    res = sandbox.run("pkg")
    assert res.returncode == 0 and res.stdout.strip() == "started by %s" % key, res


@pytest.mark.story(*STORY, ac=2)
@pytest.mark.parametrize("name,make", [("app.zip", "zip"), ("app.tar.gz", "targz"), ("app.tgz", "targz")])
@pytest.mark.parametrize("prefix", ["", "app/"], ids=["at-root", "under-one-folder"])
def test_archives_run_the_same_entry_from_root_or_one_folder(sandbox, name, make, prefix):
    """`neoc run app.zip`, `app.tar.gz` and `app.tgz` run the same entry from inside the archive, whose files may sit at its root or under the one folder that holds everything."""
    files = {"neoc.json": '{ "main": "start.luau" }', "start.luau": 'print(require("helper"))', "helper.luau": 'return "helped"'}
    (sandbox.make_zip if make == "zip" else sandbox.make_targz)(name, files, prefix=prefix)
    res = sandbox.run(name)
    assert res.returncode == 0 and res.stdout.strip() == "helped", res


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.parametrize("kind", ["dir", "zip"])
def test_inside_a_package_require_reads_only_the_packages_files(sandbox, kind):
    """Inside a package, `./` in `package.path` is the package's root and `require` reads only the package's files, never the disk around it."""
    files = {"main.luau": ('print(require("lib.util"))\n'
                           'print("first", (pcall(require, "outside")))\n'
                           'package.path = "%s/?.luau"\n'
                           'print("second", (pcall(require, "outside")))' % (sandbox.work / "elsewhere")),
             "lib/util.luau": 'return "util from package root"'}
    sandbox.write("outside.luau", 'return "outside file"')  # beside the package: the working directory
    sandbox.write("elsewhere/outside.luau", 'return "outside file"')
    if kind == "dir":
        sandbox.write_all(files, base="pkg")
        target = "pkg"
    else:
        target = sandbox.make_zip("pkg.zip", files)
    res = sandbox.run(target)
    assert res.returncode == 0, res
    assert res.stdout.splitlines() == ["util from package root", "first\tfalse", "second\tfalse"], res


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_a_native_library_in_a_package_is_extracted_to_the_cache_and_asks_permission(sandbox, native_libs):
    """A native library inside a package is written to `~/.cache/neoc/native/<sha256>/` (under `$XDG_CACHE_HOME`) and goes through the native permission prompt."""
    lib_bytes = native_libs.good.read_bytes()
    name = "hello_native." + native_libs.filename.rsplit(".", 1)[1]
    archive = sandbox.make_zip("pkg.zip", {"main.luau": 'print(require("hello_native").add(20, 22))', name: lib_bytes})
    child = sandbox.spawn("run", archive)
    prompt = answer_prompt(child, "o")
    text, status = finish(child)
    assert "neoc wants to load native module hello_native" in flat(prompt)
    assert status == 0 and "42" in text
    extracted = sorted((sandbox.cache_dir / "native").glob("*/*"))
    assert [p.name for p in extracted] == [name]
    assert len(extracted[0].parent.name) == 64 and int(extracted[0].parent.name, 16) >= 0  # a sha-256 folder
    assert extracted[0].read_bytes() == lib_bytes
    # and under $XDG_CACHE_HOME when that is set
    xdg = sandbox.root / "xdg-cache"
    res = sandbox.run("--allow", "hello_native", archive, env={"XDG_CACHE_HOME": str(xdg)})
    assert res.returncode == 0 and res.stdout.strip() == "42", res
    assert [p.name for p in (xdg / "neoc" / "native").glob("*/*")] == [name]


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_an_unallowed_native_library_in_a_package_is_refused_without_a_terminal(sandbox, native_libs):
    """...goes through the native permission prompt (refused when nobody can answer)."""
    name = "hello_native." + native_libs.filename.rsplit(".", 1)[1]
    archive = sandbox.make_zip("pkg.zip", {"main.luau": 'print(require("hello_native").add(1, 1))', name: native_libs.good.read_bytes()})
    res = sandbox.run(archive)
    assert res.returncode == 1 and "permission denied" in res.output and "hello_native" in res.output, res


def big(megabytes):
    return b"0" * (megabytes * 1024 * 1024)


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.parametrize("kind", ["zip", "dir"])
def test_over_32_mib_of_files_is_refused_with_the_limit(sandbox, kind):
    """A package over ... 32 MiB of files ... is refused with the limit that was hit."""
    if kind == "zip":
        target = sandbox.make_zip("big.zip", {"main.luau": MAIN, "blob.bin": big(33)})  # a few KiB compressed
    else:
        sandbox.write("big/main.luau", MAIN)
        sandbox.write("big/blob.luau", big(33))
        target = "big"
    res = sandbox.run(target)
    assert res.returncode == 1 and "32 MiB" in res.flat and "package ran" not in res.stdout, res


@pytest.mark.story(*STORY, ac=5)
def test_over_32_mib_of_any_files_in_a_folder_is_refused(sandbox):
    """...over 32 MiB of files (a folder's non-Luau files too, as the vault words it)."""
    sandbox.write("big/main.luau", MAIN)
    sandbox.write("big/blob.bin", big(33))
    res = sandbox.run("big")
    assert res.returncode == 1 and "32 MiB" in res.flat, res


@pytest.mark.story(*STORY, ac=5)
def test_an_archive_over_64_mib_is_refused_with_the_limit(sandbox):
    """A package over 64 MiB (an archive) ... is refused with the limit that was hit."""
    import os
    path = sandbox.work / "huge.zip"
    with zipfile.ZipFile(str(path), "w", zipfile.ZIP_STORED) as z:
        z.writestr("main.luau", MAIN)
        for i in range(5):  # random data does not compress; stored anyway
            z.writestr("blob%d.bin" % i, os.urandom(14 * 1024 * 1024))
    assert path.stat().st_size > 64 * 1024 * 1024
    res = sandbox.run(path)
    assert res.returncode == 1 and "64 MiB" in res.flat and "package ran" not in res.stdout, res


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.parametrize("kind", ["zip", "dir"])
def test_more_than_2000_entries_is_refused_with_the_limit(sandbox, kind):
    """A package ... over 2,000 entries ... is refused with the limit that was hit."""
    files = dict({"main.luau": MAIN}, **{"f%04d.txt" % i: "x" for i in range(2001)})
    if kind == "zip":
        target = sandbox.make_zip("many.zip", files)
    else:
        sandbox.write_all(files, base="many")
        target = "many"
    res = sandbox.run(target)
    assert res.returncode == 1 and "2000" in res.output and "package ran" not in res.stdout, res


@pytest.mark.story(*STORY, ac=5)
def test_a_path_over_240_characters_is_refused_with_the_limit(sandbox):
    """A package ... with a path over 240 characters is refused with the limit that was hit."""
    target = sandbox.make_zip("long.zip", {"main.luau": MAIN, "a" * 241 + ".luau": "x"})
    res = sandbox.run(target)
    assert res.returncode == 1 and "240" in res.output and "package ran" not in res.stdout, res


@pytest.mark.story(*STORY, ac=6)
def test_hidden_entries_and_node_modules_and_macosx_are_skipped(sandbox):
    """Links and hidden entries (dot-files, `node_modules`, `__MACOSX`) are skipped..."""
    files = {"main.luau": ('for _, n in ipairs({"secret", "node_modules.dep", "__MACOSX.junk", "helper"}) do\n'
                           '  print(n, (pcall(require, n)))\nend'),
             ".secret.luau": 'return 1', "secret.luau": 'return 1',
             "node_modules/dep.luau": 'return 1', "__MACOSX/junk.luau": 'return 1', "helper.luau": 'return 1'}
    # a dot-file named like a module is not reachable as `.secret`; a visible neighbour is
    res = sandbox.run(sandbox.make_zip("a.zip", files))
    assert res.returncode == 0, res
    seen = dict(line.split("\t") for line in res.stdout.splitlines())
    assert seen["node_modules.dep"] == "false" and seen["__MACOSX.junk"] == "false" and seen["helper"] == "true", res
    # a hidden entry cannot be the entry either
    only_hidden = sandbox.run(sandbox.make_zip("b.zip", {".main.luau": MAIN, "neoc.json": '{ "main": ".main.luau" }'}))
    assert only_hidden.returncode == 1 and "package ran" not in only_hidden.stdout, only_hidden


@pytest.mark.story(*STORY, ac=6)
def test_links_in_an_archive_are_skipped(sandbox):
    """Links ... are skipped."""
    path = sandbox.work / "links.tar.gz"
    with tarfile.open(str(path), "w:gz") as t:
        for name, data in {"main.luau": b'print((pcall(require, "linked")))'}.items():
            info = tarfile.TarInfo(name); info.size = len(data); t.addfile(info, io.BytesIO(data))
        link = tarfile.TarInfo("linked.luau"); link.type = tarfile.SYMTYPE; link.linkname = str(sandbox.work / "target.luau")
        t.addfile(link)
    sandbox.write("target.luau", 'return 1')
    res = sandbox.run(path)
    assert res.returncode == 0 and res.stdout.strip() == "false", res


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.parametrize("bad", ["../evil.luau", "/abs.luau", "ok/../../evil.luau"])
def test_an_entry_with_an_absolute_path_or_dotdot_refuses_the_whole_package(sandbox, bad):
    """...an entry whose path is absolute or contains `..` makes neoc refuse the whole package, naming the entry."""
    path = sandbox.work / "bad.zip"
    with zipfile.ZipFile(str(path), "w") as z:
        z.writestr("main.luau", MAIN)
        z.writestr(bad, "return 1")
    res = sandbox.run(path)
    assert res.returncode == 1 and "package ran" not in res.stdout, res
    assert bad in squash(res.output)


REQUEST = {"main.luau": 'require("@neoc/json")\nrequire("@neoc/time")\nprint("RA" .. "N")',
           "neoc.json": '{ "allow": ["@neoc/json", "@neoc/time"] }'}


@pytest.mark.story(*STORY, ac=7)
def test_a_packages_allow_list_is_one_prompt_listing_the_requested_modules(sandbox):
    """The `allow` list in a package's `neoc.json` is a request, not a grant: on the first run one prompt lists the requested modules..."""
    archive = sandbox.make_zip("app.zip", REQUEST)
    child = sandbox.spawn("run", archive)
    prompt = answer_prompt(child, "o")
    text, status = finish(child)
    assert status == 0 and "RAN" in text
    p = flat(prompt)
    assert "asks to load these modules" in p and "@neoc/json" in p and "@neoc/time" in p
    assert prompt.count("Allow?") == 1  # one prompt, not one per module
    assert not trust_files(sandbox)  # allow once keeps nothing


@pytest.mark.story(*STORY, ac=7)
def test_the_answer_to_a_request_is_stored_in_the_trust_store_keyed_by_the_archives_content(sandbox):
    """...and the answer is stored in the trust store (for an archive keyed by its content, so a changed archive asks again)."""
    archive = sandbox.make_zip("app.zip", REQUEST)
    child = sandbox.spawn("run", archive)
    answer_prompt(child, "a")
    assert finish(child)[1] == 0
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    assert (sandbox.trust_dir / ("%s.json" % digest)).exists()
    again = sandbox.run(archive)  # no terminal, nothing asked
    assert again.returncode == 0 and "RAN" in again.stdout, again
    changed = sandbox.make_zip("app.zip", dict(REQUEST, **{"note.txt": "changed"}))
    refused = sandbox.run(changed)
    assert refused.returncode == 1 and "RAN" not in refused.stdout, refused


@pytest.mark.story(*STORY, ac=7)
def test_a_directory_packages_request_answer_is_stored_in_the_trust_store(sandbox):
    """The answer is stored in the trust store (a directory's request is confirmed once as well)."""
    sandbox.write_all(REQUEST, base="pkg")
    child = sandbox.spawn("run", "pkg")
    answer_prompt(child, "a")
    assert finish(child)[1] == 0
    assert len(trust_files(sandbox)) == 1
    again = sandbox.run("pkg")
    assert again.returncode == 0 and "RAN" in again.stdout, again


@pytest.mark.story(*STORY, ac=7)
def test_without_a_terminal_the_request_is_refused_before_it_runs(sandbox):
    """Without a terminal the request is refused like any module."""
    archive = sandbox.make_zip("app.zip", REQUEST)
    res = sandbox.run(archive)
    assert res.returncode == 1 and "RAN" not in res.stdout, res
    assert "asks to load @neoc/json, @neoc/time, and there is nobody to ask" in res.flat_stderr
    assert "--allow @neoc/json,@neoc/time" in res.flat_stderr
    ok = sandbox.run("--allow", "@neoc/json,@neoc/time", archive)
    assert ok.returncode == 0 and "RAN" in ok.stdout, ok


@pytest.mark.story(*STORY, ac=7)
def test_the_working_directorys_neoc_json_plays_no_part(sandbox):
    """The working directory's `neoc.json` plays no part."""
    sandbox.write("neoc.json", '{ "allow": ["@neoc/fs"] }')  # the working directory allows @neoc/fs
    archive = sandbox.make_zip("app.zip", {"main.luau": 'require("@neoc/fs")\nprint("RA" .. "N")'})
    res = sandbox.run(archive)
    assert res.returncode == 1 and "RAN" not in res.stdout and "permission denied" in res.output, res


@pytest.mark.story(*STORY, ac=8)
@pytest.mark.parametrize("kind", ["dir", "zip"])
def test_a_package_with_no_entry_says_so_and_suggests_main(sandbox, kind):
    """A package with no entry says so and suggests setting `"main"` in `neoc.json`."""
    files = {"notes.txt": "nothing to run"}
    if kind == "dir":
        sandbox.write_all(files, base="pkg")
        target = "pkg"
    else:
        target = sandbox.make_zip("pkg.zip", files)
    res = sandbox.run(target)
    assert res.returncode == 1, res
    assert "there is no main.luau" in res.flat_stderr and 'set "main" in neoc.json' in res.flat_stderr


@pytest.mark.story(*STORY, ac=9)
@pytest.mark.parametrize("kind", ["dir", "zip"])
def test_arguments_after_the_package_reach_its_script(sandbox, kind):
    """Arguments after the package reach the package's script: every argument after it is the script's, a `--` and neoc's flags included ([decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md))."""
    files = {"main.luau": 'print(table.concat(_NEOC_ARGS, "|"))'}
    if kind == "dir":
        sandbox.write_all(files, base="pkg")
        target = "pkg"
    else:
        target = sandbox.make_zip("pkg.zip", files)
    res = sandbox.run(target, "one", "two", "--allow")
    assert res.returncode == 0 and res.stdout.strip() == "one|two|--allow", res
    res = sandbox.run(target, "--", "one")
    assert res.returncode == 0 and res.stdout.strip() == "--|one", res


@pytest.mark.story(*STORY, ac=7)
def test_a_module_allowed_always_at_a_prompt_in_a_folder_is_not_asked_about_again_by_the_request(sandbox):
    """...the accepted answer is kept in the trust store (a module allowed always at a per-module prompt is accepted too)."""
    sandbox.write("pkg/main.luau", 'require("@neoc/fs")\nprint("RA" .. "N")')
    child = sandbox.spawn("run", "pkg")
    answer_prompt(child, "a")
    text, status = finish(child)
    assert status == 0 and "RAN" in text
    assert json.loads(sandbox.read("pkg/neoc.json"))["allow"] == ["@neoc/fs"]  # the folder's own request now names it
    child = sandbox.spawn("run", "pkg")  # at a terminal: no prompt for the request either
    text, status = finish(child)
    assert status == 0 and "RAN" in text and "Allow?" not in text


@pytest.mark.story(*STORY, ac=4)
def test_a_folder_with_no_library_needs_no_home_folder(sandbox):
    """...(a folder with nothing to extract needs no cache folder, so no home folder either; an archive needs the trust store)."""
    sandbox.write("pkg/main.luau", MAIN)
    res = sandbox.run("pkg", env={"HOME": None})
    assert res.returncode == 0 and res.stdout.strip() == "package ran", res

"""Story 006: Remember answers for an archive I cannot modify."""
import hashlib
import json

import pytest

from harness.runner import answer_prompt, finish, flat, squash

STORY = ("neoc", "006")

APP = {"main.luau": 'require("@neoc/fs")\nprint("RA" .. "N")'}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def trust_file(sandbox, archive):
    return sandbox.trust_dir / ("%s.json" % sha(archive))


def allow_always(sandbox, archive, **kw):
    child = sandbox.spawn("run", archive, **kw)
    prompt = answer_prompt(child, "a")
    text, status = finish(child)
    return prompt, text, status


@pytest.mark.story(*STORY, ac=1)
@pytest.mark.parametrize("kind", ["zip", "targz"])
def test_allow_always_for_an_archive_is_written_to_a_trust_file_keyed_by_its_sha256(sandbox, kind):
    """An allow always answer for an archive is written to a per-user trust file keyed by the archive's SHA-256 (`~/.config/neoc/trust/<sha256>.json`), in the `neoc.json` format."""
    archive = (sandbox.make_zip if kind == "zip" else sandbox.make_targz)("app.zip" if kind == "zip" else "app.tar.gz", APP)
    _, text, status = allow_always(sandbox, archive)
    assert status == 0 and "RAN" in text
    assert json.loads(trust_file(sandbox, archive).read_text()) == {"allow": ["@neoc/fs"]}


@pytest.mark.story(*STORY, ac=1)
def test_the_trust_file_lives_under_xdg_config_home_when_set(sandbox):
    """...(`~/.config/neoc/trust/<sha256>.json`, or under `$XDG_CONFIG_HOME`)."""
    archive = sandbox.make_zip("app.zip", APP)
    xdg = sandbox.root / "xdg-config"
    allow_always(sandbox, archive, env={"XDG_CONFIG_HOME": str(xdg)})
    assert json.loads((xdg / "neoc" / "trust" / ("%s.json" % sha(archive))).read_text()) == {"allow": ["@neoc/fs"]}
    assert not sandbox.trust_dir.exists()


@pytest.mark.story(*STORY, ac=2)
def test_a_later_run_of_the_same_archive_does_not_ask(sandbox):
    """A later run of the same archive reads that file and does not ask about the recorded modules."""
    archive = sandbox.make_zip("app.zip", APP)
    allow_always(sandbox, archive)
    res = sandbox.run(archive)  # no terminal: it can only run if the trust file allows it
    assert res.returncode == 0 and "RAN" in res.stdout, res
    child = sandbox.spawn("run", archive)  # at a terminal: no prompt either
    text, status = finish(child)
    assert status == 0 and "RAN" in text


@pytest.mark.story(*STORY, ac=3)
def test_a_changed_archive_asks_again(sandbox):
    """A run of a changed archive (different content, so a different SHA-256) asks again."""
    archive = sandbox.make_zip("app.zip", APP)
    allow_always(sandbox, archive)
    first_hash = sha(archive)
    changed = sandbox.make_zip("app.zip", dict(APP, **{"extra.txt": "different content"}))
    assert sha(changed) != first_hash
    res = sandbox.run(changed)
    assert res.returncode == 1 and "permission denied" in res.output, res
    child = sandbox.spawn("run", changed)
    prompt = answer_prompt(child, "n")
    finish(child)
    assert "neoc wants to load @neoc/fs" in prompt


@pytest.mark.story(*STORY, ac=4)
def test_the_archive_on_disk_is_never_modified(sandbox):
    """The archive file on disk is never modified."""
    archive = sandbox.make_zip("app.zip", APP)
    before = (archive.read_bytes(), archive.stat().st_mtime_ns)
    allow_always(sandbox, archive)
    sandbox.run(archive)
    assert (archive.read_bytes(), archive.stat().st_mtime_ns) == before


@pytest.mark.story(*STORY, ac=5)
def test_the_prompt_names_the_trust_file_it_will_write(sandbox):
    """The prompt names the trust file it will write."""
    archive = sandbox.make_zip("app.zip", APP)
    child = sandbox.spawn("run", archive)
    prompt = answer_prompt(child, "n")
    finish(child)
    assert "(writes %s)" % trust_file(sandbox, archive) in flat(prompt)


@pytest.mark.story(*STORY, ac=6)
def test_an_invalid_trust_file_stops_the_run_naming_it(sandbox):
    """A trust file that is not valid stops the run with an error that names it."""
    archive = sandbox.make_zip("app.zip", APP)
    target = trust_file(sandbox, archive)
    target.parent.mkdir(parents=True)
    target.write_text("{ not json")
    res = sandbox.run(archive)
    assert res.returncode == 1 and squash(str(target)) in res.squashed and "RAN" not in res.stdout, res


@pytest.mark.story(*STORY, ac=6)
def test_an_archive_run_with_no_home_and_no_xdg_config_home_stops_saying_so(sandbox):
    """...where neither `HOME` nor `XDG_CONFIG_HOME` is set, an archive run stops saying so."""
    archive = sandbox.make_zip("app.zip", {"main.luau": 'print("RA" .. "N")'})
    res = sandbox.run(archive, env={"HOME": None})
    assert res.returncode == 1 and "RAN" not in res.stdout, res
    assert "cannot tell where to keep neoc's files" in res.flat_stderr

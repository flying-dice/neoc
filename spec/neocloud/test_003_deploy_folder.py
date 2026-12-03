"""Story 003: Deploy an app from a folder."""
import os
import subprocess

import pytest

from neocloud.helpers import HTTP, clean_env, echo_app, manifest, write_tree

STORY = "003"


def app_dir(tmp_path, name, mf=None, code=None):
    files = {"main.luau": code or echo_app("hi from a folder")}
    if mf is not None:
        files["neocloud.json"] = mf
    return write_tree(tmp_path / name, files)


@pytest.mark.story("neocloud", STORY, ac=1)
def test_deploy_makes_the_app_live_and_prints_its_url(node, tmp_path):
    """`neocloud deploy <dir>` makes the app live and prints the app's URL."""
    name = node.unique("folder")
    d = app_dir(tmp_path, name, manifest(apis=HTTP))
    r = node.cli("deploy", str(d), "--grant-declared")
    assert r.returncode == 0, r.stderr
    assert "%s/apps/%s/" % (node.url, name) in r.stdout + r.stderr
    assert node.app(name).data == "hi from a folder"


@pytest.mark.story("neocloud", STORY, ac=2)
@pytest.mark.parametrize("mf,fragment", [
    ("{ not json", None),
    (manifest(apis=["neocloud:http", "lib:compile"]), "lib:compile"),
    (manifest(apis=["lib:json", "lib:json"]), "lib:json"),
])
def test_an_invalid_manifest_or_module_is_refused_with_the_reason(node, tmp_path, mf, fragment):
    """The deploy is refused, with the reason, when the manifest is invalid, names a module NeoCloud does not offer, or
    lists a module twice."""
    name = node.unique("refused")
    r = node.cli("deploy", str(app_dir(tmp_path, name, mf)))
    assert r.returncode != 0
    msg = r.stderr + r.stdout
    assert msg.strip()
    if fragment:
        assert fragment in msg
    assert node.get("/api/apps").data["apps"].get(name) is None, "a refused deploy must not create the app"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_label_appears_on_the_revision(node, tmp_path):
    """A deploy label can be given and appears on the revision."""
    name = node.unique("label")
    r = node.cli("deploy", str(app_dir(tmp_path, name, manifest(apis=HTTP))), "-l", "spring-release")
    assert r.returncode == 0, r.stderr
    revs = node.get("/api/apps/%s/deployments" % name).data["revisions"]
    assert revs[0]["label"] == "spring-release"


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_command_works_with_url_and_token_flags_or_their_environment_variables(auth_node, tmp_path):
    """The command works against any node with `--url` and `--token`, or their environment variables."""
    name = auth_node.unique("remote")
    d = app_dir(tmp_path, name, manifest(apis=HTTP))
    flags = subprocess.run([str(auth_node.binary), "deploy", str(d), "--url", auth_node.url, "--token", auth_node.token],
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True, env=clean_env())
    assert flags.returncode == 0, flags.stderr
    name2 = auth_node.unique("remote")
    d2 = app_dir(tmp_path, name2, manifest(apis=HTTP))
    env = subprocess.run([str(auth_node.binary), "deploy", str(d2)], stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                         universal_newlines=True, env=clean_env({"NEOCLOUD_URL": auth_node.url, "NEOCLOUD_TOKEN": auth_node.token}))
    assert env.returncode == 0, env.stderr
    bad = subprocess.run([str(auth_node.binary), "deploy", str(d2), "--url", auth_node.url, "--token", "wrong"],
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True, env=clean_env())
    assert bad.returncode != 0


@pytest.mark.story("neocloud", STORY, ac=5)
def test_the_name_is_app_in_the_manifest_otherwise_the_folder(node, tmp_path):
    """The app's name is `app` in the manifest, otherwise the folder's (or file's) name."""
    named = node.unique("named")
    d = app_dir(tmp_path, "some-folder-name", manifest(app=named, apis=HTTP))
    assert node.cli("deploy", str(d)).returncode == 0
    assert named in node.get("/api/apps").data["apps"]
    folder = node.unique("byfolder")
    assert node.cli("deploy", str(app_dir(tmp_path, folder, manifest(apis=HTTP)))).returncode == 0
    assert folder in node.get("/api/apps").data["apps"]
    assert "some-folder-name" not in node.get("/api/apps").data["apps"]


@pytest.mark.story("neocloud", STORY, ac=5)
@pytest.mark.parametrize("bad", ["Notes", "-lead", "trail-", "under_score", "a" * 49, "has space"])
def test_a_bad_app_name_is_refused_with_what_to_change(node, tmp_path, bad):
    """...a name that is not lowercase letters, digits and inner hyphens (48 at most) is refused with what to change."""
    d = app_dir(tmp_path, "scratch-%s" % abs(hash(bad)), manifest(app=bad, apis=HTTP))
    r = node.cli("deploy", str(d))
    assert r.returncode != 0
    assert "can't be an app name" in r.stderr + r.stdout or "app name" in (r.stderr + r.stdout).lower()
    assert bad not in node.get("/api/apps").data["apps"]
    r = node.deploy(bad)
    assert r.status in (400, 404, 422), r


@pytest.mark.story("neocloud", STORY, ac=5)
def test_inner_hyphens_and_forty_eight_characters_are_fine(node):
    """...lowercase letters, digits and inner hyphens (48 at most)."""
    name = "a1-" + "b" * 45
    assert len(name) == 48
    assert node.deploy(name).status == 201

"""Story 009: Start an app from a template."""
import subprocess

import pytest

from neocloud.helpers import clean_env

STORY = "009"
TEMPLATES = ["hello", "notes", "platform", "collector", "conformance"]


def init(binary, cwd, *args):
    return subprocess.run([str(binary), "init"] + list(args), cwd=str(cwd), stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          universal_newlines=True, env=clean_env({"HOME": str(cwd)}))


@pytest.mark.story("neocloud", STORY, ac=1)
def test_init_writes_the_hello_template_and_t_picks_another(neocloud_bin, tmp_path):
    """`neocloud init <dir>` writes the hello template; `-t` picks another bundled template."""
    r = init(neocloud_bin, tmp_path, "myhello")
    assert r.returncode == 0, r.stderr
    assert (tmp_path / "myhello" / "main.luau").exists() and (tmp_path / "myhello" / "neocloud.json").exists()
    assert "kv" in (tmp_path / "myhello" / "main.luau").read_text()
    for t in TEMPLATES[1:]:
        r = init(neocloud_bin, tmp_path, "from-" + t, "-t", t)
        assert r.returncode == 0, (t, r.stderr)
        assert (tmp_path / ("from-" + t) / "main.luau").exists(), t
    assert (tmp_path / "from-notes" / "public").is_dir()
    assert init(neocloud_bin, tmp_path, "x", "-t", "no-such-template").returncode != 0


@pytest.mark.story("neocloud", STORY, ac=1)
def test_the_node_lists_the_bundled_templates(node):
    """...the templates are `hello`, `notes`, `platform`, `collector` and `conformance`."""
    assert sorted(node.get("/api/templates").data["templates"]) == sorted(TEMPLATES)


@pytest.mark.story("neocloud", STORY, ac=2)
@pytest.mark.parametrize("template", TEMPLATES)
def test_the_written_app_deploys_without_changes(neocloud_bin, node, tmp_path, template):
    """The written app deploys without changes (`neocloud deploy --grant-declared` leaves nothing pending)."""
    name = node.unique("t-" + template)
    assert init(neocloud_bin, tmp_path, name, "-t", template).returncode == 0
    r = node.cli("deploy", str(tmp_path / name), "--grant-declared")
    assert r.returncode == 0, r.stderr
    g = node.grants(name)
    assert g["pending"] == [] and g["granted"]
    got = node.app(name)
    assert got.status in (200, 404), got  # served: a template's own 404 is an answer; 502/500 is a broken template


@pytest.mark.story("neocloud", STORY, ac=3)
def test_templates_ship_inside_the_binary(neocloud_bin, tmp_path):
    """The templates ship inside the binary, with no network needed: init talks to no node and needs no source tree."""
    r = subprocess.run([str(neocloud_bin), "init", "offline"], cwd=str(tmp_path), stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                       universal_newlines=True, env=clean_env({"HOME": str(tmp_path), "http_proxy": "http://127.0.0.1:9",
                                                               "https_proxy": "http://127.0.0.1:9"}))
    assert r.returncode == 0, r.stderr


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_folder_with_files_is_refused_unless_forced_and_the_folder_names_the_app(neocloud_bin, node, tmp_path):
    """A folder that already has files is refused unless `--force` is given, and the folder's name is the app's name."""
    d = tmp_path / "taken-name"
    d.mkdir()
    (d / "keep.txt").write_text("mine")
    r = init(neocloud_bin, tmp_path, "taken-name")
    assert r.returncode != 0 and r.stderr.strip()
    assert not (d / "main.luau").exists()
    assert init(neocloud_bin, tmp_path, "taken-name", "--force").returncode == 0
    assert (d / "main.luau").exists() and (d / "keep.txt").read_text() == "mine"
    name = node.unique("named-by-folder")
    assert init(neocloud_bin, tmp_path, name).returncode == 0
    assert node.cli("deploy", str(tmp_path / name), "--grant-declared").returncode == 0
    assert name in node.get("/api/apps").data["apps"]

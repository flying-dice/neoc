"""Story 039: keep the default project names and data when changing release hosts."""
import pytest

from neocloud.helpers import app_archive, routed, until, view

DEFAULTS = {
    "apps": "neocloud-apps",
    "notes": "neocloud-notes",
    "calculator": "neocloud-calculator",
}
APIS = ["neocloud:http", "neocloud:kv"]


def publish(hosts, version):
    source = routed(f"""
        if req.path == "/put" then
            kv.put("saved", "kept")
            return "stored"
        elseif req.path == "/get" then
            return kv.get("saved")
        end
        return "{version}"
    """, 'local kv = require("neocloud:kv")')
    hosts.publish(version, {
        f"{name}-{version[1:]}.tar.gz": app_archive(version, apis=APIS, body=source)
        for name in DEFAULTS
    })


@pytest.mark.story("neocloud", "039", ac=(3, 4))
def test_existing_default_projects_follow_public_github_releases_without_losing_data(source_node, hosts):
    """Replay the migration and stable polling with the three default names against local release-host fixtures."""
    hosts.public = True
    publish(hosts, "v1.0.0")
    original = {}
    for name in DEFAULTS:
        path = f"/api/apps/{name}/source"
        gitlab = source_node.put(path, {"kind": "gitlab", "url": hosts.gl_origin, "token": hosts.GL_TOKEN,
                                       "location": "team/apps", "asset": f"{name}-*.tar.gz", "auto_deploy": True})
        assert gitlab.status == 200, gitlab
        accepted = source_node.post(path + "/releases/v1.0.0/accept")
        assert accepted.status == 201, accepted
        original[name] = accepted.data["revision"]
        assert source_node.app(name, "/put").text == "stored"
        changed = source_node.put(path, {"kind": "github", "url": hosts.gh_origin, "token": "",
                                        "location": "acme/apps", "asset": f"{name}-*.tar.gz", "auto_deploy": True})
        assert changed.status == 200, changed
        assert changed.data["kind"] == "github" and changed.data["token"] is False
        assert source_node.app(name, "/get").text == "kept"
    publish(hosts, "v1.1.0")
    assert until(lambda: all(view(source_node, name)["live"] == "v1.1.0" for name in DEFAULTS), 40, 0.2)
    for name, revision in original.items():
        assert source_node.app(name).text == "v1.1.0"
        assert source_node.app(name, "/get").text == "kept"
        assert set(source_node.grants(name)["granted"]) == set(APIS)
        assert source_node.app(f"{name}@{revision}").text == "v1.0.0"
    assert not hosts.leaks

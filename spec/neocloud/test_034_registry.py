"""Story 034: Let apps register in the desktop."""
import pytest

from neocloud.helpers import HTTP, routed, until

STORY = "034"
DESKTOP = routed('if req.path == "/entries" then return registry:list() end', 'local registry = require("neocloud:kv").bind("REGISTRY")')
CLIENT = routed('kv.bind("APPS"):put("client", { title = "Client", url = "/apps/client/" }) return "registered"', 'local kv = require("neocloud:kv")')


@pytest.mark.story("neocloud", STORY, ac=1)
def test_the_desktop_owns_a_registry_namespace_shared_with_all_apps_and_an_app_writes_through_a_binding(node):
    """The desktop app owns a `registry` KV namespace shared with all apps; an app writes an entry (title, URL) through a
    binding."""
    desktop = node.unique("desktop")
    r = node.post("/api/apps/%s/deployments" % desktop, {"files": {"main.luau": DESKTOP}, "apis": HTTP + ["neocloud:kv"], "grant_declared": True,
                                                       "resources": {"kv": {"registry": {"share": "*"}}}, "bindings": {"REGISTRY": {"kv": "registry"}}})
    assert r.status == 201, r
    app = node.unique("client")
    r = node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": CLIENT}, "apis": HTTP + ["neocloud:kv"], "grant_declared": True,
                                                   "bindings": {"APPS": {"kv": "%s/registry" % desktop}}})
    assert r.status == 201, r
    assert node.app(app).text == "registered"
    entries = until(lambda: node.app(desktop, "/entries").data, 5, 0.25)
    assert entries and entries[0]["key"] == "client" and entries[0]["value"] == {"title": "Client", "url": "/apps/client/"}, entries


@pytest.mark.story("neocloud", STORY, ac=2)
def test_an_entry_is_readable_by_the_desktop_at_once(node):
    """An entry appears in the desktop within 5 seconds (the platform half: the entry is readable by the owner at once;
    the desktop's own refresh lives in its own repository)."""
    desktop = node.unique("desktop")
    node.post("/api/apps/%s/deployments" % desktop, {"files": {"main.luau": DESKTOP}, "apis": HTTP + ["neocloud:kv"], "grant_declared": True,
                                                   "resources": {"kv": {"registry": {"share": "*"}}}, "bindings": {"REGISTRY": {"kv": "registry"}}})
    app = node.unique("client")
    node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": CLIENT}, "apis": HTTP + ["neocloud:kv"], "grant_declared": True,
                                               "bindings": {"APPS": {"kv": "%s/registry" % desktop}}})
    node.app(app)
    assert node.app(desktop, "/entries").data, "readable immediately"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_an_app_that_does_not_bind_the_registry_is_unaffected_and_optional_deploys_without_the_desktop(node):
    """An app that does not bind the registry is unaffected; with `optional: true` it still deploys when the desktop is
    absent."""
    plain = node.unique("plain")
    assert node.deploy(plain, {"main.luau": routed('return "plain"', 'local _ = 0')}, apis=HTTP).status == 201
    assert node.app(plain).text == "plain"
    opt = node.unique("optional")
    r = node.post("/api/apps/%s/deployments" % opt, {"files": {"main.luau": CLIENT}, "apis": HTTP + ["neocloud:kv"], "grant_declared": True,
                                                   "bindings": {"APPS": {"kv": "no-desktop-here-%s/registry" % opt, "optional": True}}})
    assert r.status == 201, r
    missing = node.post("/api/apps/%s/deployments" % node.unique("required"),
                        {"files": {"main.luau": CLIENT}, "apis": HTTP + ["neocloud:kv"], "grant_declared": True,
                         "bindings": {"APPS": {"kv": "no-desktop-here-%s/registry" % opt}}})
    assert missing.status == 400 and "isn't deployed" in missing.error

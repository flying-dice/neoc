"""Story 011: Start with no modules and grant what an app needs."""
import time

import pytest

from neocloud.helpers import HTTP, McpError, echo_app, routed, same, until

STORY = "011"

PROBE_ALL = routed('''
  local out = {}
  for _, name in ipairs(json.decode(req:text()) or {}) do end
  return "?"''', 'local json = require("lib:json")')

TRY = '''
local http = require("neocloud:http")
http.on_request(function(req)
  local ok, err = pcall(require, req.query and req.query.module or req.path:sub(2))
  return { ok = ok, err = tostring(err) }
end)
'''


def try_require(n, app, module):
    r = n.app(app, "/" + module)
    assert r.status == 200, r
    return r.data


@pytest.mark.story("neocloud", STORY, ac=1)
def test_an_app_with_no_grants_runs_pure_luau_and_nothing_else(node):
    """An app with no grants can run pure Luau and nothing else: `require` of any `neocloud:`, `lib:`, `std:` or `vnd:`
    module fails with a message saying to declare it in `apis` and grant it."""
    app = node.unique("bare")
    r = node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": TRY}, "grant": HTTP})
    assert r.status == 201, r
    offered = [o["module"] for o in node.grants(app)["offered"] if o["module"] != "neocloud:http"]
    assert len(offered) > 30
    for module in offered:
        got = try_require(node, app, module)
        assert got["ok"] is False, module
        assert "isn't granted to %s" % app in got["err"] and 'neocloud.json "apis"' in got["err"] and "grant it" in got["err"], (module, got)
    # and pure Luau needs nothing
    p = node.unique("pure")
    assert node.post("/api/apps/%s/deployments" % p, {"files": {"main.luau": 'require("neocloud:http").on_request(function() return tostring(20 + 22) end)'},
                                                      "grant": HTTP}).status == 201
    assert node.app(p).text == "42"


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_granted_module_works_and_a_declared_but_ungranted_one_stays_pending(node):
    """An app can use a module when it is granted. A module it declares but is not granted stays pending and its
    `require` fails."""
    app = node.unique("pend")
    r = node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": TRY}, "apis": HTTP + ["lib:json", "std:time"], "grant": HTTP + ["lib:json"]})
    assert r.status == 201 and same(r.data["granted"], HTTP + ["lib:json"]) and r.data["pending"] == ["std:time"], r.data
    assert try_require(node, app, "lib:json")["ok"] is True
    pending = try_require(node, app, "std:time")
    assert pending["ok"] is False and "isn't granted" in pending["err"]
    g = node.grants(app)
    assert g["pending"] == ["std:time"] and "std:time" in g["declared"]


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_grant_belongs_to_the_app_and_stays_across_revisions(node):
    """A grant belongs to the app and stays across revisions."""
    app = node.unique("stay")
    node.deploy(app, {"main.luau": TRY}, apis=HTTP + ["lib:json"])
    node.deploy(app, {"main.luau": TRY + "\n-- second"}, apis=HTTP)
    node.deploy(app, {"main.luau": TRY + "\n-- third"}, apis=HTTP, grant=False)
    assert "lib:json" in node.grants(app)["granted"]
    assert try_require(node, app, "lib:json")["ok"] is True


@pytest.mark.story("neocloud", STORY, ac=4)
@pytest.mark.parametrize("group", ["*", "neocloud:*", "lib", "all", "lib:*"])
def test_a_grant_is_for_one_module_not_a_group_or_everything(node, group):
    """A grant is for one module; there is no grant for a group of modules or for everything."""
    app = node.unique("single")
    node.deploy(app, {"main.luau": TRY}, apis=HTTP)
    r = node.post("/api/apps/%s/grants" % app, {"modules": [group]})
    assert r.status == 400, r
    r = node.post("/api/apps/%s/grants/%s" % (app, group))
    assert r.status in (400, 404), r
    assert node.grants(app)["granted"] == HTTP


@pytest.mark.story("neocloud", STORY, ac=5)
def test_revoking_a_grant_stops_the_next_require_on_every_node_within_a_second(node, node_b):
    """Revoking a grant stops the next `require` on every node within 1 second."""
    app = node.unique("revoke")
    node.deploy(app, {"main.luau": TRY}, apis=HTTP + ["std:time"])
    for n in (node, node_b):
        assert n.wait_app(app, lambda r: r.status == 200, "/std:time").data["ok"] is True
    assert node.delete("/api/apps/%s/grants/std:time" % app).status == 200
    began = time.time()
    for n in (node, node_b):
        assert until(lambda: n.app(app, "/std:time").data["ok"] is False, 3, 0.05), "%s still allows it" % n.name
    assert time.time() - began <= 1.0


@pytest.mark.story("neocloud", STORY, ac=6)
def test_handles_need_no_grant_but_building_documents_with_lib_json_does(node):
    """Values the platform hands an app (requests, KV values ... as `lib:json` handles) need no grant; only `require` is
    gated, so building documents with `require("lib:json")` still needs that grant."""
    app = node.unique("handles")
    code = routed('''
      if req.path == "/body" then return tostring(req:json():get("n")) end
      if req.path == "/kv" then require("neocloud:kv").put("k", { v = 5 }) return tostring(require("neocloud:kv").get("k"):get("v")) end
      if req.path == "/build" then local ok, err = pcall(require, "lib:json") return tostring(ok) end''', 'local _ = 0')
    assert node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": code}, "grant": HTTP + ["neocloud:kv"]}).status == 201
    assert node.app(app, "/body", method="POST", json_body={"n": 7}).text == "7"
    assert node.app(app, "/kv").text == "5"
    assert node.app(app, "/build").data == "false"


@pytest.mark.story("neocloud", STORY, ac=7)
def test_every_grant_revoke_and_acceptance_is_logged_with_who_made_it(node):
    """Every grant, revoke and acceptance is logged for the app with who or what made it (`mcp`, `console`, `cli`, `dev`,
    `install`)."""
    app = node.unique("who")
    node.deploy(app, {"main.luau": TRY}, apis=HTTP)
    node.post("/api/apps/%s/grants/lib:json?by=cli" % app)
    node.delete("/api/apps/%s/grants/lib:json?by=dev" % app)
    node.post("/api/apps/%s/grants/lib:csv" % app)
    node.mcp("grant_module", app=app, module="std:time")
    node.mcp("revoke_module", app=app, module="std:time")
    for pattern in (r"cli added to the grants: lib:json", r"dev revoked lib:json", r"console added to the grants: lib:csv",
                    r"mcp added to the grants: std:time", r"mcp revoked std:time"):
        assert node.wait_log(app, pattern), (pattern, node.log_text(app))
    by = {(e["module"], e["action"]): e["by"] for e in node.history(app)}
    assert by[("lib:json", "granted")] == "cli" and by[("lib:json", "revoked")] == "dev"
    assert by[("lib:csv", "granted")] == "console"
    assert by[("std:time", "granted")] == "mcp" and by[("std:time", "revoked")] == "mcp"


@pytest.mark.story("neocloud", STORY, ac=8)
def test_apps_are_never_offered_the_host(node):
    """Apps are never offered the filesystem, processes, raw sockets, the host environment, Docker, the keyring or raw
    database drivers."""
    app = node.unique("host")
    node.deploy(app, {"main.luau": TRY}, apis=HTTP)
    offered = {o["module"] for o in node.grants(app)["offered"]}
    for banned in ("std:fs", "std:process", "std:net", "std:env", "std:os", "std:socket", "vnd:bollard", "vnd:keyring",
                   "vnd:postgres", "vnd:tokio_postgres", "vnd:sqlx", "vnd:rusqlite", "vnd:redis", "lib:compile"):
        assert banned not in offered, banned
        r = node.post("/api/apps/%s/grants/%s" % (app, banned))
        assert r.status == 400, (banned, r)
    assert "neocloud:http" in offered and len(offered) >= 40


@pytest.mark.story("neocloud", STORY, ac=9)
def test_a_module_neocloud_never_offers_cannot_be_declared_granted_or_required(node):
    """A module NeoCloud never offers (`lib:compile`, `std:fs`) cannot be declared, granted or required: it is refused
    naming the module."""
    app = node.unique("never")
    r = node.deploy(app, {"main.luau": TRY}, apis=HTTP + ["lib:compile", "std:fs"])
    assert r.status == 400 and "`lib:compile`" in r.error and "`std:fs`" in r.error, r
    node.deploy(app, {"main.luau": TRY}, apis=HTTP)
    g = node.post("/api/apps/%s/grants/lib:compile" % app)
    assert g.status == 400 and "`lib:compile`" in g.error, g
    for module in ("lib:compile", "std:fs"):
        got = try_require(node, app, module)
        assert got["ok"] is False and "not found" in got["err"]
    with pytest.raises(McpError, match="lib:compile"):
        node.mcp("grant_module", app=app, module="lib:compile")

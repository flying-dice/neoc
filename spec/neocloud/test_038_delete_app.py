"""Story 038: Delete an app (REST, command line and MCP; the console's action is covered by the console's stories)."""
import pytest

from neocloud.helpers import HTTP, FakeHosts, app_archive, psql, routed, until

STORY = "038"
APIS = HTTP + ["neocloud:kv", "neocloud:sql", "neocloud:queue", "neocloud:cache", "neocloud:env", "lib:json"]

CODE = routed('''
  if req.path == "/seed" then
    kv.put("k", { v = 1 })
    named:put("n", { v = 2 })
    cache.set("c", "1")
    sql.exec("CREATE TABLE IF NOT EXISTS t (v int)")
    sql.exec("INSERT INTO t VALUES (7)")
    return "seeded"
  end
  if req.path == "/read" then
    local ok, rows = pcall(function() return sql.query("SELECT count(*)::int AS n FROM t") end)
    if not ok then return "no table" end
    return rows
  end''', '''
local kv = require("neocloud:kv")
local named = kv.bind("NAMED")
local sql = require("neocloud:sql")
local cache = require("neocloud:cache")
require("neocloud:queue").on_message("jobs", function() error("keep it dead") end)''')
BODY = {"queues": {"jobs": {"max_retries": 0}}, "resources": {"kv": {"named": {}}}, "bindings": {"NAMED": {"kv": "named"}}, "vars": {"A": "1"}}


def seeded(node, name):
    assert node.deploy(name, {"main.luau": CODE}, apis=APIS, **BODY).status == 201
    assert node.app(name, "/seed").text == "seeded", node.app(name, "/seed")
    assert node.put("/api/apps/%s/secrets/S" % name, {"value": "shh"}).status in (200, 204)
    node.post("/api/apps/%s/queues/jobs/messages" % name, {"body": {"x": 1}})
    assert until(lambda: node.get("/api/apps/%s/queues" % name).data["dead_letters"], 20)


@pytest.mark.story("neocloud", STORY, ac=1)
def test_deleting_an_app_removes_it_and_frees_its_name(node):
    """`DELETE /api/apps/<app>` removes the app: it is no longer listed, answers 404, and its name can be used again."""
    name = node.unique("gone")
    seeded(node, name)
    assert node.app(name, "/read").data[0]["n"] == 1
    r = node.delete("/api/apps/%s" % name)
    assert r.status == 200 and r.data["deleted"] is True, r
    assert name not in node.get("/api/apps").data["apps"]
    assert all(p["name"] != name for p in node.get("/api/projects").data["projects"])
    assert node.wait_app(name, lambda r: r.status == 404)
    assert node.delete("/api/apps/%s" % name).status == 404
    assert node.get("/api/apps/%s/grants" % name).status == 404
    # the same name starts from nothing
    assert node.deploy(name, {"main.luau": CODE}, apis=APIS, **BODY).status == 201
    assert node.wait_app(name, lambda r: r.text == "no table", "/read"), node.app(name, "/read")
    assert node.get("/api/apps/%s/secrets" % name).data == {"secrets": []}


@pytest.mark.story("neocloud", STORY, ac=2)
def test_everything_the_app_owned_is_removed(node):
    """Its revisions, grants and history, secrets, logs, KV (default and named), SQL schema and role, queues and dead
    letters, cache and catalog source are removed."""
    name = node.unique("owned")
    seeded(node, name)
    assert node.history(name) and until(lambda: node.logs(name), 10)
    role = "nc_app_" + name.replace("-", "_")
    before = psql(node, "select count(*) from pg_roles where rolname = '%s'" % role)
    assert node.delete("/api/apps/%s" % name).status == 200
    assert node.get("/api/apps/%s/deployments" % name).data == {"revisions": []}
    assert until(lambda: node.get("/api/apps/%s/logs" % name).data["lines"] == [], 8), "late log lines of the app stayed"
    assert node.get("/api/apps/%s/kv" % name).data["entries"] == []
    assert node.get("/api/apps/%s/kv" % name, params={"namespace": "named"}).data["entries"] == []
    assert node.get("/api/apps/%s/secrets" % name).data == {"secrets": []}
    if before is not None:
        assert before == "1"
        counts = psql(node, "select (select count(*) from pg_roles where rolname = '{r}') + (select count(*) from pg_namespace where nspname = '{r}')"
                      " + (select count(*) from queue_messages where app = '{a}') + (select count(*) from dead_letters where app = '{a}')"
                      " + (select count(*) from kv where app = '{a}' or app like '{a}.%') + (select count(*) from cache_strings where app = '{a}')"
                      " + (select count(*) from app_grants where app = '{a}') + (select count(*) from grant_history where app = '{a}')"
                      " + (select count(*) from secrets where app = '{a}') + (select count(*) from revisions where app = '{a}')"
                      " + (select count(*) from sources where app = '{a}')".format(r=role, a=name))
        assert counts == "0", counts


@pytest.mark.story("neocloud", STORY, ac=2)
def test_the_catalog_source_goes_with_the_app(source_node):
    """...and its catalog source and releases."""
    hosts = FakeHosts()
    try:
        n = source_node
        hosts.publish("v1.0.0", {"del-1.0.0.tar.gz": app_archive("v1.0.0")})
        name = n.unique("sourced")
        n.put("/api/apps/%s/source" % name, {"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps", "asset": "del-*"})
        n.post("/api/apps/%s/source/releases/v1.0.0/accept" % name)
        assert n.get("/api/apps/%s/source" % name).status == 200
        assert n.delete("/api/apps/%s" % name).status == 200
        assert n.get("/api/apps/%s/source" % name).status == 404
    finally:
        hosts.close()


BIND_OWNER = routed('return "owner"', 'local _ = 0')
BIND_USER = routed('return "user"', 'local _ = 0')


@pytest.mark.story("neocloud", STORY, ac=3)
def test_an_app_others_bind_is_refused_unless_forced(node):
    """It is refused (409), naming the apps that bind what it shares, unless forced; a forced deletion leaves the
    binders' bindings failing with the reason when used."""
    owner, user, optional = node.unique("owner"), node.unique("user"), node.unique("optional")
    assert node.post("/api/apps/%s/deployments" % owner, {"files": {"main.luau": BIND_OWNER}, "apis": HTTP, "grant_declared": True,
                                                         "resources": {"kv": {"shared": {"share": "*"}}}}).status == 201
    for app, optional_flag in ((user, False), (optional, True)):
        binding = {"kv": "%s/shared" % owner}
        if optional_flag:
            binding["optional"] = True
        assert node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": BIND_USER}, "apis": HTTP + ["neocloud:kv"], "grant_declared": True,
                                                            "bindings": {"SHARED": binding}}).status == 201
    refused = node.delete("/api/apps/%s" % owner)
    assert refused.status == 409 and user in refused.error and "KV namespace shared" in refused.error and optional not in refused.error, refused
    assert node.app(owner).text == "owner", "a refused deletion changes nothing"
    assert node.mcp_raw("delete_app", app=owner)["result"]["isError"] is True
    forced = node.delete("/api/apps/%s" % owner, params={"force": "true"})
    assert forced.status == 200 and any(user in b for b in forced.data["unbound"]), forced
    assert node.wait_app(owner, lambda r: r.status == 404)
    assert node.app(user).text == "user", "the binder keeps serving"
    assert node.wait_log(user, r"binding SHARED can't be used: %s isn't deployed" % owner)


@pytest.mark.story("neocloud", STORY, ac=4)
def test_every_node_stops_serving_a_deleted_app(node, node_b):
    """Every node stops serving it."""
    name = node.unique("both")
    seeded(node, name)
    assert node_b.app(name, "/read").data[0]["n"] == 1
    assert node.delete("/api/apps/%s" % name).status == 200
    for n in (node, node_b):
        assert n.wait_app(name, lambda r: r.status == 404, timeout=10), n.name


@pytest.mark.story("neocloud", STORY, ac=5)
def test_the_command_line_and_mcp_delete_too(node):
    """`neocloud apps rm <app>` and the MCP `delete_app` tool delete the same way (the command line takes `--force`)."""
    one, two = node.unique("cli"), node.unique("mcp")
    node.deploy(one, apis=HTTP)
    node.deploy(two, apis=HTTP)
    out = node.cli("apps", "rm", one)
    assert out.returncode == 0 and "deleted %s" % one in out.stdout, out
    assert node.get("/api/apps/%s/grants" % one).status == 404
    assert node.cli("apps", "rm", one).returncode != 0
    assert node.mcp("delete_app", app=two)["deleted"] is True
    assert node.get("/api/apps/%s/grants" % two).status == 404

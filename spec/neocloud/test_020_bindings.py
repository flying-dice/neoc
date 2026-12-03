"""Story 020: Share a resource and bind to another app's."""
import pytest

from neocloud.helpers import HTTP, routed, until

STORY = "020"
APIS = HTTP + ["neocloud:kv", "neocloud:sql", "neocloud:queue"]

OWNER = routed('''
  if req.path == "/registry" then return registry:list() end
  if req.path == "/seed" then
    catalog:put("featured", { app = "notes" })
    ledger:exec("CREATE TABLE IF NOT EXISTS entries (id serial PRIMARY KEY, amount int)")
    ledger:exec("INSERT INTO entries (amount) VALUES ($1)", { 42 })
    return "seeded"
  end
  if req.path == "/jobs" then return kv.list({ prefix = "job:" }) end''', '''
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local queue = require("neocloud:queue")
local registry = kv.bind("REGISTRY")
local catalog = kv.bind("CATALOG")
local ledger = sql.bind("LEDGER")
queue.on_message("jobs", function(message) kv.put("job:" .. message.id, message:body()) end)''')

BINDER = routed('''
  local ok, result = pcall(function()
    if req.path == "/register" then kv.bind("REGISTRY"):put("binder", { title = "Binder" }) return "registered" end
    if req.path == "/catalog" then return kv.bind("CATALOG"):get("featured") end
    if req.path == "/catalog-write" then kv.bind("CATALOG"):put("featured", "mine") return "wrote" end
    if req.path == "/ledger" then return sql.bind("LEDGER"):query("SELECT sum(amount)::int AS total FROM entries") end
    if req.path == "/ledger-write" then sql.bind("LEDGER"):exec("DELETE FROM entries") return "deleted" end
    if req.path == "/ledger-sneaky" then return sql.bind("LEDGER"):query("SELECT nextval('entries_id_seq') AS id") end
    if req.path == "/ledger-toggle" then
      return sql.bind("LEDGER"):query("SELECT set_config('transaction_read_only', 'off', true), nextval('entries_id_seq') AS id")
    end
    if req.path == "/send" then return { id = queue.bind("JOBS"):send({ from = "binder" }) } end
    if req.path == "/unbound" then return kv.bind("NOPE"):get("x") end
    return "?"
  end)
  if ok then return result end
  do return http.response(403, { error = tostring(result) }) end''', '''
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local queue = require("neocloud:queue")''')


class Pair:
    def __init__(self, node, share_registry=True):
        self.node = node
        self.owner, self.binder = node.unique("owner"), node.unique("binder")
        self.deploy_owner(share_registry)

    def owner_body(self, share_registry=True):
        return {"files": {"main.luau": OWNER}, "apis": APIS, "grant_declared": True,
                "queues": {"jobs": {"share": [self.binder]}},
                "resources": {"kv": {"registry": {"share": "*"} if share_registry else {}, "catalog": {"share": [self.binder], "access": "read"}},
                              "sql": {"ledger": {"share": "*", "access": "read"}}},
                "bindings": {"REGISTRY": {"kv": "registry"}, "CATALOG": {"kv": "catalog"}, "LEDGER": {"sql": "ledger"}}}

    def deploy_owner(self, share_registry=True):
        r = self.node.post("/api/apps/%s/deployments" % self.owner, self.owner_body(share_registry))
        assert r.status == 201, r
        return r

    def binder_body(self, **bindings):
        b = {"REGISTRY": {"kv": "%s/registry" % self.owner}, "CATALOG": {"kv": "%s/catalog" % self.owner},
             "LEDGER": {"sql": "%s/ledger" % self.owner}, "JOBS": {"queue": "%s/jobs" % self.owner}}
        b.update(bindings)
        return {"files": {"main.luau": BINDER}, "apis": APIS, "grant_declared": True, "bindings": b}

    def deploy_binder(self, **bindings):
        return self.node.post("/api/apps/%s/deployments" % self.binder, self.binder_body(**bindings))


@pytest.fixture(scope="module")
def pair(node):
    p = Pair(node)
    assert node.app(p.owner, "/seed").text == "seeded"
    r = p.deploy_binder()
    assert r.status == 201, r
    return p


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_resource_is_private_until_its_owner_shares_it(node):
    """A resource is private until its owner sets `share` to `*` or to a list of apps."""
    p = Pair(node, share_registry=False)
    r = p.deploy_binder()
    assert r.status == 400 and "%s doesn't share its KV namespace registry with %s" % (p.owner, p.binder) in r.error, r
    p.deploy_owner(share_registry=True)
    assert p.deploy_binder().status == 201
    outsider = node.unique("outsider")
    r = node.post("/api/apps/%s/deployments" % outsider, {"files": {"main.luau": "return nil"}, "bindings": {"X": {"kv": "%s/catalog" % p.owner}}})
    assert r.status == 400 and "doesn't share its KV namespace catalog with %s" % outsider in r.error, r


@pytest.mark.story("neocloud", STORY, ac=2)
def test_read_access_lets_others_read_only_and_a_hidden_write_is_refused(node, pair):
    """`access: read` lets others read only; a read-only SQL binding fails any write, including one hidden in a query."""
    assert node.app(pair.binder, "/catalog").data == {"app": "notes"}
    w = node.app(pair.binder, "/catalog-write")
    assert w.status == 403 and "read-only" in w.error
    assert node.app(pair.binder, "/ledger").data[0]["total"] == 42
    w = node.app(pair.binder, "/ledger-write")
    assert w.status == 403 and "read-only" in w.error
    sneaky = node.app(pair.binder, "/ledger-sneaky")
    assert sneaky.status == 403 and "read-only transaction" in sneaky.error
    assert node.app(pair.binder, "/ledger-toggle").status == 403
    assert node.app(pair.binder, "/ledger").data[0]["total"] == 42, "nothing was written"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_queue_binding_can_send_and_only_the_owner_consumes(node, pair):
    """A queue binding can send; only the owner consumes."""
    sent = node.app(pair.binder, "/send")
    assert sent.status == 200 and isinstance(sent.data["id"], int)
    got = until(lambda: node.app(pair.owner, "/jobs").data, 15)
    assert got and got[0]["value"] == {"from": "binder"}
    assert node.app(pair.binder, "/jobs").status != 200 or not node.get("/api/apps/%s/queues" % pair.binder).data["dead_letters"]


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_binders_deploy_is_refused_with_the_reason_and_optional_deploys_anyway(node, pair):
    """A binder's deploy is refused, with the reason, when the owner does not share it, has no such resource or is not
    deployed; `optional: true` deploys anyway and use then fails with the reason."""
    app = node.unique("binder2")
    body = lambda b: {"files": {"main.luau": "return nil"}, "bindings": {"X": b}}
    r = node.post("/api/apps/%s/deployments" % app, body({"sql": "%s/nothing" % pair.owner}))
    assert r.status == 400 and "%s has no SQL database nothing" % pair.owner in r.error, r
    r = node.post("/api/apps/%s/deployments" % app, body({"kv": "no-such-owner-%s/registry" % app}))
    assert r.status == 400 and "isn't deployed" in r.error, r
    r = node.post("/api/apps/%s/deployments" % app, body({"queue": "%s/jobs" % pair.owner}))
    assert r.status == 400 and "doesn't share its queue jobs" in r.error, r
    loner = node.unique("loner")
    code = ('local http = require("neocloud:http")\nlocal kv = require("neocloud:kv")\n'
            'http.on_request(function() local ok, problem = pcall(function() kv.bind("APPS"):put("loner", { title = "Loner" }) end) '
            'return { ok = ok, problem = tostring(problem) } end)\n')
    r = node.post("/api/apps/%s/deployments" % loner, {"files": {"main.luau": code}, "apis": HTTP + ["neocloud:kv"], "grant_declared": True,
                                                        "bindings": {"APPS": {"kv": "ghost-%s/registry" % loner, "optional": True}}})
    assert r.status == 201, r
    used = node.app(loner).data
    assert used["ok"] is False and "isn't deployed" in used["problem"]


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_binder_writes_into_the_owners_shared_namespace(node):
    """...a binder whose bindings are shared with it works (writes through a shared binding reach the owner)."""
    p = Pair(node)
    assert p.deploy_binder().status == 201
    assert node.app(p.binder, "/register").text == "registered"
    listed = node.app(p.owner, "/registry").data
    assert listed[0]["key"] == "binder" and listed[0]["value"]["title"] == "Binder"


@pytest.mark.story("neocloud", STORY, ac=5)
def test_an_owners_deploy_reloads_its_binders_so_a_removed_share_stops_working(node):
    """An owner's deploy reloads its binders, so a removed share stops working within 1 second and the binder's other
    bindings keep working."""
    import time
    p = Pair(node)
    node.app(p.owner, "/seed")
    assert p.deploy_binder().status == 201
    assert node.app(p.binder, "/register").text == "registered"
    p.deploy_owner(share_registry=False)
    began = time.time()
    r = until(lambda: (lambda x: x if x.status == 403 else None)(node.app(p.binder, "/register")), 5, 0.05)
    assert r is not None and "%s doesn't share its KV namespace registry with %s" % (p.owner, p.binder) in r.error, r
    assert time.time() - began <= 1.5
    assert node.app(p.binder, "/catalog").data == {"app": "notes"}, "its other bindings keep working"
    assert node.wait_log(p.binder, "binding REGISTRY can't be used", level="warn")


@pytest.mark.story("neocloud", STORY, ac=6)
def test_the_overview_shows_what_an_app_owns_who_it_is_shared_with_and_what_it_binds(node, pair):
    """The Overview shows what an app owns, who each is shared with, and what it binds (the revision's bundle carries
    exactly that)."""
    rev = node.get("/api/apps").data["apps"][pair.owner]
    bundle = node.get("/api/apps/%s/deployments/%s" % (pair.owner, rev)).data["bundle"]
    assert bundle["resources"]["kv"]["registry"]["share"] == "*"
    assert bundle["resources"]["kv"]["catalog"] == {"share": [pair.binder], "access": "read"}
    assert bundle["resources"]["sql"]["ledger"]["access"] == "read"
    assert bundle["bindings"]["LEDGER"] == {"sql": "ledger"}
    brev = node.get("/api/apps").data["apps"][pair.binder]
    assert node.get("/api/apps/%s/deployments/%s" % (pair.binder, brev)).data["bundle"]["bindings"]["JOBS"] == {"queue": "%s/jobs" % pair.owner}


@pytest.mark.story("neocloud", STORY, ac=7)
def test_only_kv_queues_and_sql_can_be_shared_the_cache_cannot(node):
    """Only KV namespaces, queues and SQL databases can be shared; the cache cannot."""
    app = node.unique("cachey")
    r = node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": "return nil"}, "resources": {"cache": {"hot": {"share": "*"}}}})
    assert r.status in (400, 422) and "cache" in r.error, r

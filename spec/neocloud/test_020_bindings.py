"""Story 020 and NEOC-582: Share resources and import them by URI."""
import pytest

from neocloud.helpers import HTTP, psql, routed, until

STORY = "020"

OWNER = routed('''
  if req.path == "/registry" then return registry:list() end
  if req.path == "/seed" then
    catalog:put("featured", { app = "notes" })
    ledger:exec("CREATE TABLE IF NOT EXISTS entries (id serial PRIMARY KEY, amount int)")
    ledger:exec("INSERT INTO entries (amount) VALUES ($1)", { 42 })
    return "seeded"
  end
  if req.path == "/jobs" then return kv.list({ prefix = "job:" }) end
''', '''
local kv = require("neocloud:kv")
local registry = require("kv://RESOURCE_OWNER/registry")
local catalog = require("kv://RESOURCE_OWNER/catalog")
local ledger = require("sql://RESOURCE_OWNER/ledger")
require("neocloud:queue").on_message("jobs", function(message) kv.put("job:" .. message.id, message:body()) end)
''')

CONSUMER = routed('''
  local ok, result = pcall(function()
    if req.path == "/register" then
      registry = registry or require("kv://RESOURCE_OWNER/registry")
      registry:put("consumer", { title = "Consumer" })
      return "registered"
    end
    if req.path == "/catalog" then return require("kv://RESOURCE_OWNER/catalog"):get("featured") end
    if req.path == "/catalog-write" then require("kv://RESOURCE_OWNER/catalog"):put("featured", "mine") end
    if req.path == "/ledger" then return require("sql://RESOURCE_OWNER/ledger"):query("SELECT sum(amount)::int AS total FROM entries") end
    if req.path == "/ledger-write" then require("sql://RESOURCE_OWNER/ledger"):exec("DELETE FROM entries") end
    if req.path == "/ledger-sneaky" then return require("sql://RESOURCE_OWNER/ledger"):query("SELECT nextval('entries_id_seq') AS id") end
    if req.path == "/ledger-toggle" then
      return require("sql://RESOURCE_OWNER/ledger"):query("SELECT set_config('transaction_read_only', 'off', true), nextval('entries_id_seq') AS id")
    end
    if req.path == "/send" then return { id = require("queue://RESOURCE_OWNER/jobs"):send({ from = "consumer" }) } end
    if req.path == "/unlisted" then return require("kv://RESOURCE_OWNER/unlisted"):get("x") end
  end)
  return if ok then result else http.response(403, { error = tostring(result) })
''', "local registry")


class Pair:
    def __init__(self, node, share_registry=True):
        self.node = node
        self.owner, self.consumer = node.unique("owner"), node.unique("consumer")
        self.deploy_owner(share_registry)
        r = node.deploy(self.consumer, {"main.luau": CONSUMER.replace("RESOURCE_OWNER", self.owner)},
                        resource_allowlist=[f"kv://{self.owner}/registry", f"kv://{self.owner}/catalog",
                                            f"sql://{self.owner}/ledger", f"queue://{self.owner}/jobs"])
        assert r.status == 201, r

    def deploy_owner(self, share_registry=True):
        r = self.node.deploy(self.owner, {"main.luau": OWNER.replace("RESOURCE_OWNER", self.owner)},
                             apis=HTTP + ["neocloud:kv", "neocloud:queue"],
                             queues={"jobs": {"share": [self.consumer]}},
                             resources={
                                 "kv": {"registry": {"share": "*"} if share_registry else {},
                                        "catalog": {"share": [self.consumer], "access": "read"}},
                                 "sql": {"ledger": {"share": "*", "access": "read"}},
                             },
                             resource_allowlist=[f"kv://{self.owner}/*", f"sql://{self.owner}/ledger"])
        assert r.status == 201, r


@pytest.fixture(scope="module")
def pair(node):
    p = Pair(node)
    assert node.app(p.owner, "/seed").text == "seeded"
    return p


@pytest.mark.story("neocloud", STORY, ac=(2, 3))
def test_consumer_and_provider_must_both_allow_access(node):
    """A provider share and a matching consumer allowlist entry are independently required."""
    p = Pair(node, share_registry=False)
    denied = node.app(p.consumer, "/register")
    assert denied.status == 403 and "doesn't share" in denied.error
    p.deploy_owner(share_registry=True)
    assert node.app(p.consumer, "/register").text == "registered"
    assert node.app(p.owner, "/registry").data[0]["value"] == {"title": "Consumer"}
    assert "resource_allowlist" in node.app(p.consumer, "/unlisted").error

    outsider = node.unique("outsider")
    assert node.deploy(outsider, {"main.luau": CONSUMER.replace("RESOURCE_OWNER", p.owner)},
                       resource_allowlist=[f"kv://{p.owner}/catalog"]).status == 201
    denied = node.app(outsider, "/catalog")
    assert denied.status == 403 and "doesn't share" in denied.error


@pytest.mark.story("neocloud", STORY, ac=4)
def test_read_access_lets_others_read_only_and_a_write_through_query_is_refused(node, pair):
    """Read-only KV and SQL imports refuse writes."""
    assert node.app(pair.consumer, "/catalog").data == {"app": "notes"}
    w = node.app(pair.consumer, "/catalog-write")
    assert w.status == 403 and "read-only" in w.error
    assert node.app(pair.consumer, "/ledger").data[0]["total"] == 42
    w = node.app(pair.consumer, "/ledger-write")
    assert w.status == 403 and "read-only" in w.error
    sneaky = node.app(pair.consumer, "/ledger-sneaky")
    assert sneaky.status == 403 and "read-only transaction" in sneaky.error
    assert node.app(pair.consumer, "/ledger-toggle").status == 403
    assert node.app(pair.consumer, "/ledger").data[0]["total"] == 42


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_queue_import_can_send_and_only_the_owner_consumes(node, pair):
    """A queue import can send; its owner consumes."""
    sent = node.app(pair.consumer, "/send")
    assert sent.status == 200 and isinstance(sent.data["id"], int)
    got = until(lambda: node.app(pair.owner, "/jobs").data, 15)
    assert got and got[0]["value"] == {"from": "consumer"}


@pytest.mark.story("neocloud", STORY, ac=(1, 2, 7))
def test_allowlist_requires_valid_uris_and_replaces_named_bindings(node):
    """New deployments accept valid allowlists and reject historical bindings with migration guidance."""
    app = node.unique("manifest")
    for pattern in ("kv://app", "ipc://app/group/tool", "sql://UPPER/schema", "cache://app/hot"):
        result = node.deploy(app, resource_allowlist=[pattern])
        assert result.status == 400 and "resource_allowlist" in result.error
    result = node.deploy(app, bindings={"APPS": {"kv": "apps/registry"}})
    assert result.status == 400 and "resource_allowlist" in result.error
    assert node.deploy(app, resource_allowlist=["kv://future-app/registry", "ipc://*/tools_*"]).status == 201


@pytest.mark.story("neocloud", STORY, ac=(1, 2))
def test_default_uris_reach_the_original_data(node):
    """Each app's implicit KV and SQL storage can be addressed without changing scope."""
    app = node.unique("defaults")
    code = routed('''
  require("neocloud:kv").put("day", "Monday")
  require("neocloud:sql").exec("CREATE TABLE IF NOT EXISTS events (day text)")
  require("neocloud:sql").exec("INSERT INTO events VALUES ('Monday')")
  local kv = require("kv://RESOURCE_OWNER/@default")
  local sql = require("sql://RESOURCE_OWNER/@default")
  return { day = kv:get("day"), sql_day = sql:query("SELECT day FROM events"):get(1):get("day"), uri = kv.uri }
'''.replace("RESOURCE_OWNER", app))
    assert node.deploy(app, {"main.luau": code}, apis=HTTP + ["neocloud:kv", "neocloud:sql"],
                       resource_allowlist=[f"kv://{app}/@default", f"sql://{app}/@default"]).status == 201
    assert node.app(app).data == {"day": "Monday", "sql_day": "Monday", "uri": f"kv://{app}/@default"}


@pytest.mark.story("neocloud", STORY, ac=(1, 2, 4))
def test_owner_can_address_an_implicit_queue(node):
    """An owner can import its own implicit queue and send to it."""
    app = node.unique("own-queue")
    address = f"queue://{app}/jobs"
    code = routed('''
  if req.path == "/send" then return { id = jobs:send("payload") } end
  return require("neocloud:kv").get("message")
''', '''
local jobs = require("QUEUE_URI")
require("neocloud:queue").on_message("jobs", function(message)
  require("neocloud:kv").put("message", message:body())
end)
'''.replace("QUEUE_URI", address))
    assert node.deploy(app, {"main.luau": code}, apis=HTTP + ["neocloud:queue", "neocloud:kv"],
                       resource_allowlist=[address]).status == 201
    sent = node.app(app, "/send")
    assert sent.status == 200 and sent.data["id"] > 0, sent
    assert until(lambda: node.app(app).text == "payload", 15)


@pytest.mark.story("neocloud", STORY, ac=7)
def test_rollback_to_a_stored_revision_with_bindings(node):
    """Already-stored revisions can still resolve their historical bindings on rollback."""
    app = node.unique("old-binding")
    legacy = routed('registry:put("key", "historic") return registry:get("key")',
                    'local registry = require("neocloud:kv").bind("REGISTRY")')
    deployed = node.deploy(app, {"main.luau": legacy}, apis=HTTP + ["neocloud:kv"], resources={"kv": {"registry": {}}})
    assert deployed.status == 201
    revision = deployed.data["revision"]
    # Restore the legacy manifest shape directly into the disposable spec database.
    updated = psql(node, f"""
        UPDATE revisions SET bundle = bundle || '{{"bindings": {{"REGISTRY": {{"kv": "registry"}}}}}}'::jsonb
        WHERE app = '{app}' AND id = '{revision}' RETURNING id
    """)
    assert updated is not None and revision in updated
    assert node.get(f"/api/apps/{app}/deployments/{revision}").data["bundle"]["bindings"]["REGISTRY"]["kv"] == "registry"
    assert node.deploy(app).status == 201
    result = node.post(f"/api/apps/{app}/rollback", {"revision": revision})
    assert result.status == 200, result
    assert node.wait_app(app, lambda r: r.text == "historic")


@pytest.mark.story("neocloud", STORY, ac=5)
def test_revoking_a_share_invalidates_a_retained_handle(limits_node):
    """A retained handle rechecks the provider while other imports keep working."""
    p = Pair(limits_node)
    assert limits_node.app(p.owner, "/seed").text == "seeded"
    assert limits_node.app(p.consumer, "/register").text == "registered"
    p.deploy_owner(share_registry=False)
    denied = limits_node.app(p.consumer, "/register")
    assert denied.status == 403 and "doesn't share" in denied.error
    assert limits_node.app(p.consumer, "/catalog").data == {"app": "notes"}


@pytest.mark.story("neocloud", STORY, ac=8)
def test_bundles_include_sharing_and_allowlist_for_the_overview(node, pair):
    """The revision exposes its sharing declarations and its resource allowlist."""
    revisions = node.get("/api/apps").data["apps"]
    bundle = node.get(f"/api/apps/{pair.owner}/deployments/{revisions[pair.owner]}").data["bundle"]
    assert bundle["resources"]["kv"]["registry"]["share"] == "*"
    assert bundle["resources"]["kv"]["catalog"] == {"share": [pair.consumer], "access": "read"}
    assert bundle["resources"]["sql"]["ledger"]["access"] == "read"
    consumer_bundle = node.get(f"/api/apps/{pair.consumer}/deployments/{revisions[pair.consumer]}").data["bundle"]
    assert f"queue://{pair.owner}/jobs" in consumer_bundle["resource_allowlist"]


@pytest.mark.story("neocloud", STORY, ac=(1, 2, 3, 5, 6, 9))
def test_ipc_glob_uses_later_provider_on_another_node(node, node_b):
    """A glob matches new providers, invokes only the flat declared exports and stops working on revoke or removal."""
    consumer, provider = node.unique("importer"), node.unique("exporter")
    code = routed('''
  local ok, result = pcall(function()
    local fn = require("ipc://RESOURCE_OWNER/" .. req.path:sub(2))
    local value, missing, owned = fn({ title = "Note" }, nil, "from consumer")
    assert(missing == nil and owned == "from consumer")
    return value:get("result")
  end)
  return if ok then result else http.response(403, { error = tostring(result) })
'''.replace("RESOURCE_OWNER", provider))
    assert node.deploy(consumer, {"main.luau": code}, resource_allowlist=["ipc://*/tools_*"]).status == 201
    assert "isn't deployed" in node_b.app(consumer, "/tools_create").error

    provider_code = '''
local env = require("neocloud:env")
return {
  tools_create = function(note, omitted, sender)
    assert(omitted == nil)
    return { result = env.get("PREFIX") .. note:get("title") }, nil, sender
  end,
  tools_undeclared = function() return "inaccessible" end,
  tools_private = function() return "private" end,
  other = function() return "outside the allowlist" end,
}
'''
    provider_settings = {"apis": ["neocloud:env"], "vars": {"PREFIX": "Created "}}
    exports = {"tools_create": {"share": [consumer]}, "tools_private": {}, "other": {"share": "*"}}
    assert node.deploy(provider, {"main.luau": provider_code}, exports=exports, **provider_settings).status == 201
    created = node_b.app(consumer, "/tools_create")
    assert created.text == "Created Note", created
    assert "has no exported function" in node_b.app(consumer, "/tools_undeclared").error
    assert "doesn't share" in node_b.app(consumer, "/tools_private").error
    assert "resource_allowlist" in node_b.app(consumer, "/other").error

    exports["tools_create"] = {}
    assert node.deploy(provider, {"main.luau": provider_code}, exports=exports, **provider_settings).status == 201
    assert "doesn't share" in node_b.app(consumer, "/tools_create").error
    assert node.delete(f"/api/apps/{provider}").status == 200
    assert "isn't deployed" in node_b.app(consumer, "/tools_create").error


@pytest.mark.story("neocloud", STORY, ac=(2, 5, 6))
def test_retained_ipc_import_from_a_lua_module_rechecks_export(limits_node):
    """A local module can import an export, and a retained callable rechecks the provider on use."""
    node = limits_node
    consumer, provider = node.unique("cached"), node.unique("ipc")
    address = f"ipc://{provider}/hello"
    provider_files = {"main.luau": 'return { hello = function() return "hello" end }'}
    assert node.deploy(provider, provider_files, exports={"hello": {"share": "*"}}).status == 201
    code = routed('''
  local ok, result = pcall(fn)
  return if ok then result else http.response(403, { error = tostring(result) })
''', 'local fn = require("functions")')
    assert node.deploy(consumer, {"main.luau": code, "functions.luau": f'return require("{address}")'},
                       resource_allowlist=[address]).status == 201
    assert node.app(consumer).text == "hello"
    assert node.deploy(provider, provider_files).status == 201
    denied = node.app(consumer)
    assert denied.status == 403 and "has no exported function" in denied.error


@pytest.mark.story("neocloud", STORY, ac=5)
def test_a_provider_deploy_retries_a_consumer_with_an_older_pool(node):
    """A consumer kept on an older revision can recover when its provider deploys."""
    consumer, provider = node.unique("fallback"), node.unique("late-exporter")
    old = routed('return "previous"')
    assert node.deploy(consumer, {"main.luau": old}).status == 201
    assert node.app(consumer).text == "previous"
    new = routed('return hello()', f'local hello = require("ipc://{provider}/tools_hello")')
    result = node.deploy(consumer, {"main.luau": new}, resource_allowlist=["ipc://*/tools_*"])
    assert result.status == 201
    assert node.wait_log(consumer, "isn't deployed")
    assert node.app(consumer).text == "previous"
    export = 'return { tools_hello = function() return "later" end }'
    assert node.deploy(provider, {"main.luau": export}, exports={"tools_hello": {"share": "*"}}).status == 201
    assert node.wait_app(consumer, lambda r: r.text == "later", timeout=8)

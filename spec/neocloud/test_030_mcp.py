"""Story 030: Operate NeoCloud as an agent (MCP)."""
import json

import pytest

from neocloud.helpers import HTTP, McpError, app_archive, echo_app, until

STORY = "030"
ALL_TOOLS = ["platform_info", "cluster_status", "list_apps", "list_revisions", "deploy_app", "catalog_app", "sync_releases",
             "deploy_release", "accept_release", "list_grants", "grant_module", "revoke_module", "grant_history", "rollback_app",
             "invoke_app", "read_logs", "list_secrets", "set_secret", "delete_secret", "kv_list", "sql", "send_queue_message",
             "queue_status", "redrive_dead_letters", "list_adapters", "list_projects", "init_app", "delete_app", "get_revision",
             "add_source", "remove_source", "set_grants", "install_adapter", "set_adapter_active", "remove_adapter"]
NOOP_ADAPTER = "return { export_batch = function(batch) end }"


@pytest.fixture(scope="module")
def world(source_node):
    """An app deployed directly plus a catalog app with two releases (v1 live, v2 held) on a fake host."""
    from neocloud.helpers import FakeHosts
    hosts = FakeHosts()
    n = source_node
    direct = n.unique("agent")
    code = ('local http = require("neocloud:http")\nlocal kv = require("neocloud:kv")\n'
            'require("neocloud:queue").on_message("q", function() error("no") end)\n'
            'http.on_request(function() kv.put("k", { v = 1 }) return "hi" end)\n')
    r = n.deploy(direct, {"main.luau": code}, apis=HTTP + ["neocloud:kv", "neocloud:queue"], queues={"q": {"max_retries": 0}})
    assert r.status == 201
    n.app(direct)
    hosts.publish("v1.0.0", {"mcp-1.0.0.tar.gz": app_archive("v1.0.0")})
    cat = n.unique("catalog")
    n.put("/api/apps/%s/source" % cat, {"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps", "asset": "mcp-*"})
    n.post("/api/apps/%s/source/releases/v1.0.0/accept" % cat)
    hosts.publish("v2.0.0", {"mcp-2.0.0.tar.gz": app_archive("v2.0.0", apis=HTTP + ["@neoc/json"])})
    yield n, direct, cat, hosts
    hosts.close()


def gone(n, name):
    """Deploy an app, delete it through MCP, and see it gone."""
    n.deploy(name, apis=HTTP)
    return n.mcp("delete_app", app=name)["deleted"] is True and name not in n.mcp("list_apps")


def add_source(n, hosts):
    name = n.unique("src")
    # `token` is also the name of `Node.mcp`'s own parameter (the API token), so the arguments go in as they are
    arguments = {"app": name, "kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps", "asset": "mcp-*"}
    result = n.rpc("tools/call", {"name": "add_source", "arguments": arguments}).data["result"]
    assert not result.get("isError"), result
    return dict(json.loads(result["content"][0]["text"]), app=name)


def installed(n):
    name = n.unique("mcpad")
    return n.mcp("install_adapter", name=name, port="telemetry", source=NOOP_ADAPTER)


def toggled(n):
    name = installed(n)["name"]
    try:
        return n.mcp("set_adapter_active", name=name, active=False)["active"] is False
    finally:
        n.mcp("remove_adapter", name=name)


def tools(node):
    return [t["name"] for t in node.rpc("tools/list").data["result"]["tools"]]


@pytest.mark.story("neocloud", STORY, ac=1)
def test_mcp_answers_tool_calls_over_stateless_json_rpc_with_the_api_token(auth_node):
    """`/mcp` answers tool calls over stateless JSON-RPC with the same token as the API."""
    assert auth_node.rpc("tools/list", token=None).status == 401
    assert auth_node.rpc("tools/list", token="wrong").status == 401
    ok = auth_node.rpc("tools/list")
    assert ok.status == 200 and ok.data["jsonrpc"] == "2.0" and ok.data["id"] == 1 and len(ok.data["result"]["tools"]) == len(ALL_TOOLS)
    assert auth_node.mcp("list_apps") is not None
    for version in ("2025-11-25", "2025-06-18", "2025-03-26"):
        r = auth_node.rpc("initialize", {"protocolVersion": version})
        assert r.data["result"]["protocolVersion"] == version and r.data["result"]["serverInfo"]["name"] == "neocloud", r
    # stateless: no session header is needed or handed out, and a fresh call works with nothing before it
    assert "mcp-session-id" not in {k.lower() for k in ok.headers}
    assert auth_node.rpc("bogus").data["error"]["code"] == -32601


@pytest.mark.story("neocloud", STORY, ac=2)
def test_the_server_lists_exactly_the_documented_tools(node):
    """Each operation in the API and MCP proposal is available as a tool (design 002 lists them)."""
    assert sorted(tools(node)) == sorted(ALL_TOOLS)
    for t in node.rpc("tools/list").data["result"]["tools"]:
        assert t["description"] and t["inputSchema"]["type"] == "object", t


@pytest.mark.story("neocloud", STORY, ac=2)
@pytest.mark.parametrize("tool", ALL_TOOLS)
def test_every_listed_tool_works(world, tool):
    """...each listed tool does its operation."""
    n, app, cat, hosts = world
    calls = {
        "platform_info": lambda: n.mcp("platform_info")["adapters"]["cache"] == "postgres",
        "cluster_status": lambda: n.mcp("cluster_status")[0]["name"] == "spec-source",
        "list_apps": lambda: app in n.mcp("list_apps"),
        "list_revisions": lambda: n.mcp("list_revisions", app=app)[0]["active"] is True,
        "deploy_app": lambda: n.mcp("deploy_app", app=n.unique("viamcp"), files={"main.luau": echo_app()}, apis=HTTP, grant_declared=True)["revision"],
        "catalog_app": lambda: n.mcp("catalog_app", app=cat)["live"] == "v1.0.0",
        "sync_releases": lambda: n.mcp("sync_releases", app=cat)["app"] == cat,
        "deploy_release": lambda: n.mcp("deploy_release", app=cat, tag="v2.0.0")["needs_approval"] is True,
        "accept_release": lambda: n.mcp("accept_release", app=cat, tag="v2.0.0")["live"] is True,
        "list_grants": lambda: "neocloud:http" in n.mcp("list_grants", app=app)["granted"],
        "grant_module": lambda: "@neoc/time" in n.mcp("grant_module", app=app, module="@neoc/time")["granted"],
        "revoke_module": lambda: "@neoc/time" not in n.mcp("revoke_module", app=app, module="@neoc/time")["granted"],
        "grant_history": lambda: n.mcp("grant_history", app=app)["history"][0]["by"] == "mcp",
        "rollback_app": lambda: n.mcp("rollback_app", app=app, revision=n.mcp("list_revisions", app=app)[0]["id"])["held"] is False,
        "invoke_app": lambda: n.mcp("invoke_app", app=app, path="/")["body"] == "hi",
        "read_logs": lambda: until(lambda: n.mcp("read_logs", app=app, limit=5), 10),
        "list_secrets": lambda: n.mcp("list_secrets", app=app) is not None,
        "set_secret": lambda: n.mcp("set_secret", app=app, name="S", value="v") is not None and "S" in n.mcp("list_secrets", app=app),
        "delete_secret": lambda: n.mcp("delete_secret", app=app, name="S") is not None and "S" not in n.mcp("list_secrets", app=app),
        "kv_list": lambda: any(e["key"] == "k" for e in n.mcp("kv_list", app=app)),
        "sql": lambda: n.mcp("sql", app=app, sql="select 1 as one")["rows"][0]["one"] == 1,
        "send_queue_message": lambda: isinstance(n.mcp("send_queue_message", app=app, queue="q", body={"a": 1})["id"], int),
        "queue_status": lambda: "dead_letters" in n.mcp("queue_status", app=app),
        "redrive_dead_letters": lambda: "redriven" in n.mcp("redrive_dead_letters", app=app),
        "list_adapters": lambda: isinstance(n.mcp("list_adapters"), list),
        "list_projects": lambda: app in json.dumps(n.mcp("list_projects")),
        "init_app": lambda: n.mcp("init_app", app=n.unique("tpl"), template="hello")["revision"],
        "delete_app": lambda: gone(n, n.unique("doomed")),
        "get_revision": lambda: "main.luau" in n.mcp("get_revision", app=app, revision=n.mcp("list_revisions", app=app)[0]["id"])["files"],
        "add_source": lambda: add_source(n, hosts)["location"] == "acme/apps",
        "remove_source": lambda: n.mcp("remove_source", app=add_source(n, hosts)["app"])["removed"] is True,
        "set_grants": lambda: set(n.mcp("set_grants", app=app, modules=HTTP + ["neocloud:kv", "neocloud:queue"])["granted"]) == set(HTTP + ["neocloud:kv", "neocloud:queue"]),
        "install_adapter": lambda: n.mcp("remove_adapter", name=installed(n)["name"]) is not None,
        "set_adapter_active": lambda: toggled(n),
        "remove_adapter": lambda: n.mcp("remove_adapter", name=installed(n)["name"])["removed"],
    }
    if tool == "grant_history":
        n.mcp("grant_module", app=app, module="@neoc/csv")
    assert calls[tool]()


@pytest.mark.story("neocloud", STORY, ac=2)
@pytest.mark.parametrize("missing", ["list_projects", "add_source", "install_adapter", "init_app", "get_revision", "set_grants", "delete_app"])
def test_every_operation_of_the_api_is_a_tool(node, missing):
    """Each operation in the API and MCP proposal is available as a tool: (a tool for) the operation the REST API has and
    MCP lacks."""
    assert missing in tools(node)


@pytest.mark.story("neocloud", STORY, ac=3)
def test_deploys_and_rollbacks_name_the_app_and_what_changed(world):
    """A tool that changes something names the app and what changed in its result (deploys and rollbacks do)."""
    n, app, cat, hosts = world
    name = n.unique("named")
    out = n.mcp("deploy_app", app=name, files={"main.luau": echo_app()}, apis=HTTP, grant_declared=True)
    assert out["app"] == name and out["revision"] and out["granted"] == HTTP
    rb = n.mcp("rollback_app", app=name, revision=out["revision"])
    assert rb["app"] == name or name in json.dumps(rb)


@pytest.mark.story("neocloud", STORY, ac=3)
@pytest.mark.parametrize("tool,args", [("set_secret", {"name": "A", "value": "v"}), ("delete_secret", {"name": "A"}),
                                       ("redrive_dead_letters", {}), ("grant_module", {"module": "@neoc/csv"}),
                                       ("revoke_module", {"module": "@neoc/csv"})])
def test_every_changing_tool_names_the_app(world, tool, args):
    """...a tool that changes something names the app (the secret, redrive and grant tools too)."""
    n, app, cat, hosts = world
    assert app in json.dumps(n.mcp(tool, app=app, **args))


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_grant_revoke_or_acceptance_through_mcp_is_recorded_as_mcp(world):
    """A grant, revoke or acceptance made through MCP is recorded as made by `mcp`, in the app's log and per app in the
    console."""
    n, app, cat, hosts = world
    n.mcp("grant_module", app=app, module="@neoc/hex")
    n.mcp("revoke_module", app=app, module="@neoc/hex")
    n.mcp("deploy_app", app=app, files={"main.luau": echo_app()}, apis=HTTP, grant=["@neoc/diff"])
    by = {(e["module"], e["action"]): e["by"] for e in n.history(app)}
    assert by[("@neoc/hex", "granted")] == "mcp" and by[("@neoc/hex", "revoked")] == "mcp" and by[("@neoc/diff", "granted")] == "mcp"
    assert n.wait_log(app, r"mcp added to the grants: @neoc/hex") and n.wait_log(app, r"mcp revoked @neoc/hex")


@pytest.mark.story("neocloud", STORY, ac=4)
def test_accepting_a_release_through_mcp_is_recorded_as_mcp(source_node):
    """...acceptance (of a release, with `accept_release`)."""
    from neocloud.helpers import FakeHosts
    hosts = FakeHosts()
    try:
        n = source_node
        hosts.publish("v1.0.0", {"acc-1.0.0.tar.gz": app_archive("v1.0.0", apis=HTTP + ["@neoc/csv"])})
        app = n.unique("accept")
        n.put("/api/apps/%s/source" % app, {"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps", "asset": "acc-*"})
        assert n.mcp("accept_release", app=app, tag="v1.0.0")["live"] is True
        assert any(e["by"] == "mcp" and e["module"] == "@neoc/csv" for e in n.history(app))
    finally:
        hosts.close()


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_log_line_of_an_accepted_release_says_it_was_mcp(source_node):
    """...recorded as made by `mcp`, in the app's log (for an acceptance)."""
    from neocloud.helpers import FakeHosts
    hosts = FakeHosts()
    try:
        n = source_node
        hosts.publish("v1.0.0", {"acc-1.0.0.tar.gz": app_archive("v1.0.0", apis=HTTP + ["@neoc/csv"])})
        app = n.unique("acceptlog")
        n.put("/api/apps/%s/source" % app, {"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps", "asset": "acc-*"})
        n.mcp("accept_release", app=app, tag="v1.0.0")
        assert n.wait_log(app, r"accepted release v1\.0\.0")
        assert "mcp" in n.log_text(app)
    finally:
        hosts.close()


@pytest.mark.story("neocloud", STORY, ac=5)
def test_a_refusal_from_an_operation_says_what_to_do_next(world):
    """An error says what to do next (refusals from the operations do)."""
    n, app, cat, hosts = world
    with pytest.raises(McpError) as e:
        n.mcp("grant_module", app=app, module="@neoc/compile")
    assert "isn't a module NeoCloud offers" in str(e.value)
    with pytest.raises(McpError) as e:
        n.mcp("rollback_app", app=app, revision="deadbeef")
    assert "no such revision" in str(e.value)
    with pytest.raises(McpError) as e:
        n.mcp("deploy_app", app=n.unique("x"), files={"main.luau": "x"}, apis=["nope:module"])
    assert "nope:module" in str(e.value)


@pytest.mark.story("neocloud", STORY, ac=5)
def test_a_protocol_error_says_what_to_do_next(node):
    """...an error says what to do next (an unknown tool names the tools that exist)."""
    err = node.mcp_raw("no_such_tool")["error"]["message"]
    assert "tools/list" in err or "list_apps" in err or "available" in err.lower(), err

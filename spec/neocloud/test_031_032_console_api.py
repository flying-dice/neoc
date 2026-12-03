"""Stories 031 and 032: the API behind the console's Projects screen and app pages.

The screens themselves (search box, cards, dialogs, editors) are covered by Storybook in crates/neocloud/console; here
each screen's data is checked: what it reads and what its buttons call."""
import pytest

from neocloud.helpers import HTTP, app_archive, echo_app, routed, same, view

CONSOLE_UI = "UI behaviour is covered by Storybook in crates/neocloud/console"


@pytest.mark.story("neocloud", "031", ac=1)
def test_projects_shows_the_nodes_and_a_card_per_app_with_revision_content_and_newer_or_held_release(source_node, hosts):
    """Projects shows the cluster's nodes and a card per app with its live revision, what it holds and any newer or held
    release."""
    n = source_node
    direct = n.unique("card")
    n.deploy(direct, {"main.luau": echo_app(), "public/a.txt": "a"}, apis=HTTP + ["lib:json"], vars={"A": "1"}, crons=["*/5 * * * *"])
    hosts.publish("v1.0.0", {"c-1.0.0.tar.gz": app_archive("v1.0.0")})
    cat = n.unique("held")
    n.put("/api/apps/%s/source" % cat, {"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps", "asset": "c-*"})
    n.post("/api/apps/%s/source/releases/v1.0.0/accept" % cat)
    hosts.publish("v2.0.0", {"c-2.0.0.tar.gz": app_archive("v2.0.0", apis=HTTP + ["lib:csv"])})
    n.post("/api/apps/%s/source/sync" % cat)
    assert "spec-source" in [x["name"] for x in n.get("/api/cluster").data["nodes"]]
    cards = {p["name"]: p for p in n.get("/api/projects").data["projects"]}
    d = cards[direct]
    assert d["revision"] == n.get("/api/apps").data["apps"][direct] and d["assets"] == 1 and d["vars"] == 1 and d["crons"] == ["*/5 * * * *"]
    assert d["pending"] == [] and d["source"] is None
    c = cards[cat]
    assert c["source"]["kind"] == "github" and c["source"]["latest"] == "v2.0.0" and c["source"]["needs_approval"] == "v2.0.0"
    assert c["source"]["extra"] == ["lib:csv"] and c["revision"]


@pytest.mark.story("neocloud", "031", ac=2)
def test_add_from_releases_and_new_from_template_are_available(node):
    """Add from releases and New from template are on the screen (the calls behind them: `GET /api/sources`, `PUT
    .../source`, `GET /api/templates`, `POST .../init`)."""
    assert [k["kind"] for k in node.get("/api/sources").data["kinds"]] == ["github", "gitlab"]
    assert "hello" in node.get("/api/templates").data["templates"]
    app = node.unique("fromtpl")
    r = node.post("/api/apps/%s/init" % app, {"template": "hello"})
    assert r.status == 201 and r.data["revision"], r
    assert node.grants(app)["pending"] == [] and node.grants(app)["granted"], "a template's modules are granted when it is created"
    assert node.app(app).status == 200
    again = node.post("/api/apps/%s/init" % app, {"template": "hello"})
    assert again.status == 409 and "there is already an app called %s" % app in again.error
    assert node.post("/api/apps/%s/init" % node.unique("x"), {"template": "no-such"}).status in (400, 404)


@pytest.mark.story("neocloud", "031", ac=3)
def test_opening_a_card_shows_that_apps_pages(node):
    """Opening a card shows that app's pages (every per-app page has its data route)."""
    app = node.unique("pages")
    node.deploy(app, {"main.luau": echo_app()}, apis=HTTP)
    for path in ("deployments", "grants", "grants-history", "secrets", "kv", "queues", "logs"):
        assert node.get("/api/apps/%s/%s" % (app, path)).status == 200, path
    assert node.post("/api/apps/%s/sql" % app, {"sql": "select 1 as one"}).status == 200
    assert node.app(app).status == 200


@pytest.mark.story("neocloud", "031", ac=4)
@pytest.mark.skip(reason="the search box filters the loaded list in the browser; " + CONSOLE_UI)
def test_projects_can_be_searched_by_name():
    """Projects can be searched by name."""


@pytest.mark.story("neocloud", "032", ac=1)
def test_the_request_runner_calls_the_app_and_shows_the_response(node):
    """Overview has a request runner that calls the app and shows the response (`POST /api/apps/<app>/invoke`; the
    body shown is cut at 64 KiB)."""
    app = node.unique("runner")
    code = routed('if req.path == "/big" then return string.rep("x", 100000) end\n'
                  'if req.path == "/echo" then return req.method .. ":" .. req:text() .. ":" .. req.path end', 'local _ = 0')
    node.deploy(app, {"main.luau": code}, apis=HTTP)
    r = node.post("/api/apps/%s/invoke" % app, {"method": "POST", "path": "/echo", "body": "payload", "headers": {"x-probe": "yes"}})
    assert r.status == 200 and r.data["status"] == 200 and r.data["body"] == "POST:payload:/echo" and r.data["node"] == "spec-a"
    assert r.data["headers"]["x-neocloud-revision"] == node.get("/api/apps").data["apps"][app]
    big = node.post("/api/apps/%s/invoke" % app, {"path": "/big"}).data
    assert big["truncated"] is True and len(big["body"]) == 64 * 1024
    assert node.post("/api/apps/%s/invoke" % app, {"path": "/nope"}).data["status"] == 404


@pytest.mark.story("neocloud", "032", ac=2)
def test_the_code_editor_deploys_and_shows_the_resulting_revision(node):
    """The code editor deploys and shows the resulting revision (a deploy that leaves modules pending says so)."""
    app = node.unique("editor")
    r = node.deploy(app, {"main.luau": echo_app("v1")}, apis=HTTP + ["lib:json"], grant=False)
    assert r.status == 201 and r.data["revision"] and r.data["label"] and same(r.data["pending"], HTTP + ["lib:json"]), r.data
    got = node.get("/api/apps/%s/deployments/%s" % (app, r.data["revision"])).data
    assert got["bundle"]["files"] == {"main.luau": echo_app("v1")}


@pytest.mark.story("neocloud", "032", ac=3)
def test_deployments_lists_revisions_with_preview_and_make_live(node):
    """Deployments lists revisions with Preview and Rollback (labelled Make live)."""
    app = node.unique("revs")
    a = node.deploy(app, {"main.luau": echo_app("a")}, apis=HTTP, label="first").data["revision"]
    b = node.deploy(app, {"main.luau": echo_app("b")}, apis=HTTP, label="second").data["revision"]
    revs = node.get("/api/apps/%s/deployments" % app).data["revisions"]
    assert [r["id"] for r in revs] == [b, a] and [r["label"] for r in revs] == ["second", "first"], "newest first"
    assert [r["active"] for r in revs] == [True, False]
    assert node.app("%s@%s" % (app, a)).text == "a"
    assert node.post("/api/apps/%s/rollback" % app, {"revision": a}).status == 200
    assert node.get("/api/apps/%s/deployments" % app).data["revisions"][1]["active"] is True


@pytest.mark.story("neocloud", "032", ac=4)
def test_environment_key_value_sql_queues_and_logs_pages_have_their_data(node):
    """Environment holds variables, secrets and modules; Key-value browses namespaces; SQL runs a statement; Queues shows
    dead letters and Redrive; Logs is live (and Key-value is read-only)."""
    app = node.unique("env")
    code = routed('require("neocloud:kv").put("n:1", 1) return "ok"', 'local _ = 0')
    node.deploy(app, {"main.luau": code}, apis=HTTP + ["neocloud:kv"], vars={"GREETING": "hi"})
    node.app(app)
    p = [x for x in node.get("/api/projects").data["projects"] if x["name"] == app][0]
    assert p["vars"] == 1 and p["granted"]
    node.put("/api/apps/%s/secrets/S" % app, {"value": "v"})
    assert node.get("/api/apps/%s/secrets" % app).data == {"secrets": ["S"]}
    kv = node.get("/api/apps/%s/kv" % app, params={"prefix": "n:"}).data["entries"]
    assert kv[0]["key"] == "n:1"
    assert node.put("/api/apps/%s/kv" % app, {"key": "a", "value": 1}).status in (404, 405), "key-value is read-only"
    assert node.post("/api/apps/%s/sql" % app, {"sql": "create table t (v int)"}).status == 200
    assert node.get("/api/apps/%s/queues" % app).data["dead_letters"] == []
    assert node.post("/api/apps/%s/dead-letters/redrive" % app).data == {"redriven": 0}
    assert node.wait_log(app, "deployed")


@pytest.mark.story("neocloud", "032", ac=5)
def test_releases_shows_the_source_for_a_catalog_app_and_says_directly_deployed_otherwise(source_node, hosts):
    """Releases (for an app installed from releases) shows its source, webhook and releases; for any other app it says the
    app is deployed directly."""
    n = source_node
    direct = n.unique("direct")
    n.deploy(direct)
    assert n.get("/api/apps/%s/source" % direct).status == 404
    hosts.publish("v1.0.0", {"r-1.0.0.tar.gz": app_archive("v1.0.0")})
    cat = n.unique("fromrel")
    n.put("/api/apps/%s/source" % cat, {"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps", "asset": "r-*"})
    v = view(n, cat)
    assert v["kind"] == "github" and v["webhook"]["path"].startswith("/api/webhooks/%s/" % cat) and v["releases"][0]["tag"] == "v1.0.0"
    assert [p for p in n.get("/api/projects").data["projects"] if p["name"] == direct][0]["source"] is None

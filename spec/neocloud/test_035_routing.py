"""Story 035: Reach an app by path or by its own host name."""
import pytest

from neocloud.helpers import HTTP, echo_app, json_app, routed, until

STORY = "035"
KINDS = routed('''
  local p = req.path
  if p == "/text" then return "plain text" end
  if p == "/json" then return json.object():set("a", 1) or nil end
  if p == "/handle" then local o = json.object() o:set("a", 1) return o end
  if p == "/response" then return http.response(201, "made", { ["x-extra"] = "yes" }) end
  if p == "/table" then return { ok = true, list = { 1, 2 } } end
  if p == "/nothing" then return nil end
  if p == "/number" then return 42 end
  if p == "/function" then return function() end end
  if p == "/raise" then error("handler exploded") end
  return http.response(404, "not found")''', 'local json = require("lib:json")')
# routed() turns "nothing" into a 404, so the 204 case needs a handler of its own
NOTHING = 'require("neocloud:http").on_request(function(req) return nil end)\n'
NO_HANDLER = 'local http = require("neocloud:http")\nlocal x = 1\n'
APIS = HTTP + ["lib:json"]


@pytest.fixture(scope="module")
def app(limits_node):
    name = limits_node.unique("route")
    files = {"main.luau": KINDS, "public/index.html": "<h1>home</h1>", "public/style.css": "body{}", "public/data.json": "{}",
             "public/logo.svg": "<svg/>", "public/app.js": "1", "public/notes.txt": "txt", "public/sub/page.html": "<p>sub</p>"}
    assert limits_node.deploy(name, files, apis=APIS).status == 201
    return name


@pytest.mark.story("neocloud", STORY, ac=1)
def test_path_and_host_routes_reach_the_live_revision_and_a_stored_one(limits_node, app):
    """`/apps/<app>/…` and `<app>.<domain>/…` reach the live revision; `/apps/<app>@<revision>/…` and
    `<revision>.<app>.<domain>/…` reach one stored revision (the app domain is `spec.test` on this node)."""
    n = limits_node
    old = n.get("/api/apps").data["apps"][app]
    new = n.deploy(app, {"main.luau": echo_app("newer")}, apis=HTTP).data["revision"]
    try:
        assert n.wait_app(app, lambda r: r.text == "newer")
        assert n.request("GET", "/", token=None, headers={"host": "%s.spec.test" % app}).text == "newer"
        assert n.request("GET", "/", token=None, headers={"host": "%s.spec.test:8080" % app}).text == "newer"
        assert n.app("%s@%s" % (app, old), "/text").text == "plain text"
        assert n.request("GET", "/text", token=None, headers={"host": "%s.%s.spec.test" % (old, app)}).text == "plain text"
    finally:
        n.post("/api/apps/%s/rollback" % app, {"revision": old})
        n.wait_app(app, lambda r: r.status == 200, "/text")


@pytest.mark.story("neocloud", STORY, ac=2)
def test_public_files_are_served_before_the_handler_and_slash_serves_index_html(limits_node, app):
    """A GET or HEAD for a file under the app's `public/` folder is answered from the revision before the app's handler
    runs; `/` serves `public/index.html`."""
    n = limits_node
    root = n.app(app, "/")
    assert root.text == "<h1>home</h1>" and root.headers["content-type"].startswith("text/html")
    assert n.app(app, "/sub/page.html").text == "<p>sub</p>"
    for path, ctype in (("/style.css", "text/css"), ("/data.json", "application/json"), ("/logo.svg", "image/svg+xml"),
                        ("/app.js", "javascript"), ("/notes.txt", "text/plain")):
        r = n.app(app, path)
        assert r.status == 200 and ctype in r.headers["content-type"], (path, r.headers)
    head = n.app(app, "/style.css", method="HEAD")
    assert head.status == 200 and head.text == ""
    assert n.app(app, "/style.css", method="POST").text != "body{}", "only GET and HEAD are served from public/"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_every_answer_carries_the_node_and_revision_headers(limits_node, app):
    """Every answer from an app carries `x-neocloud-node` and `x-neocloud-revision`."""
    rev = limits_node.get("/api/apps").data["apps"][app]
    for path in ("/text", "/style.css", "/raise", "/nothing-here", "/"):
        r = limits_node.app(app, path)
        assert r.headers["x-neocloud-node"] == "spec-limits" and r.headers["x-neocloud-revision"] == rev, (path, dict(r.headers))


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_handler_may_answer_with_text_a_handle_a_response_a_table_or_nothing(limits_node, app):
    """A handler may answer with text (200), a JSON handle (200, JSON), `http.response(status, body, headers)`, a plain
    table of plain values (200, JSON) or nothing (204); anything else is a 500 that says what is allowed."""
    n = limits_node
    t = n.app(app, "/text")
    assert t.status == 200 and t.text == "plain text"
    h = n.app(app, "/handle")
    assert h.status == 200 and h.headers["content-type"].startswith("application/json") and h.data == {"a": 1}
    r = n.app(app, "/response")
    assert r.status == 201 and r.text == "made" and r.headers["x-extra"] == "yes"
    tb = n.app(app, "/table")
    assert tb.status == 200 and tb.headers["content-type"].startswith("application/json") and tb.data == {"ok": True, "list": [1, 2]}
    for bad in ("/number", "/function"):
        e = n.app(app, bad)
        assert e.status == 500 and "http handler returns a string, a lib:json handle, an http.response(...) or nil" in e.error, (bad, e)
    none = limits_node.unique("nothing")
    limits_node.deploy(none, {"main.luau": NOTHING}, apis=HTTP)
    r = limits_node.wait_app(none, lambda r: r.status == 204)
    assert r is not None and r.text == "", limits_node.app(none)


@pytest.mark.story("neocloud", STORY, ac=5)
def test_no_handler_501_a_raising_handler_500_and_an_unloadable_app_502(limits_node, app):
    """An app with no HTTP handler answers 501 `the app registered no http handler`, a handler that raises answers 500
    with the error, and an app a node cannot load answers 502."""
    n = limits_node
    quiet = n.unique("quiet")
    n.deploy(quiet, {"main.luau": NO_HANDLER}, apis=HTTP)
    r = n.wait_app(quiet, lambda r: r.status == 501)
    assert r is not None and "the app registered no http handler" in r.error, n.app(quiet)
    raised = n.app(app, "/raise")
    assert raised.status == 500 and "handler exploded" in raised.error
    broken = n.unique("broken")
    n.deploy(broken, {"main.luau": "this is not luau ("}, apis=HTTP)
    assert n.app(broken).status == 502 and "failed to load" in n.app(broken).error


@pytest.mark.story("neocloud", STORY, ac=6)
def test_a_request_body_over_8_mib_is_refused_with_413(limits_node, app):
    """A request body over 8 MiB is refused with 413."""
    assert limits_node.app(app, "/text", method="POST", data=b"x" * (9 * 1024 * 1024)).status == 413


@pytest.mark.story("neocloud", STORY, ac=7)
def test_unknown_apps_revisions_and_hosts_answer_404_and_slash_redirects_to_the_console(limits_node, app):
    """An unknown app or revision answers 404; a host that is neither an app's nor under the app domain answers 404
    (`use /apps/<app>/, <app>.<domain> or /console/`), except `/`, which redirects to the console."""
    n = limits_node
    assert n.app("no-such-app-anywhere").status == 404
    assert n.app("%s@%s" % (app, "0123456789abcdef")).status == 404
    other = n.request("GET", "/whatever", token=None, headers={"host": "elsewhere.example.org"})
    assert other.status == 404 and "/apps/<app>/" in other.error and "/console/" in other.error, other
    root = n.request("GET", "/", token=None, headers={"host": "elsewhere.example.org"})
    assert root.status in (301, 302, 303, 307, 308) and root.headers["location"].rstrip("/").endswith("/console"), root
    assert n.request("GET", "/", token=None, headers={"host": "no-such.spec.test"}).status == 404

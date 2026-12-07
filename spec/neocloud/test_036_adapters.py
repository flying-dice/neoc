"""Story 036 (and the adapter criterion of story 028): install a telemetry adapter."""
import json
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

from neocloud.helpers import CRATE, HTTP, bind_host, node_host, routed, until

WEBHOOK = (CRATE / "adapters" / "webhook.luau").read_text()
PRINTER = routed('print("tick " .. req.path) return "ok"', 'local _ = 0')


class Sink:
    """A tiny HTTP server the adapters call: records bodies, redirects, answers big, answers slowly."""

    def __init__(self):
        self.records, self.batches, self.paths = [], [], []
        outer = self

        class H(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *a):
                pass

            def _send(self, status, body=b"", headers=None):
                self.send_response(status)
                for k, v in (headers or {}).items():
                    self.send_header(k, v)
                self.send_header("content-length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self):
                outer.paths.append(self.path)
                if self.path == "/redirect":
                    return self._send(302, b"", {"location": "/final"})
                if self.path == "/big":
                    return self._send(200, b"a" * (9 * 1024 * 1024))
                if self.path == "/slow":
                    time.sleep(3)
                    return self._send(200, b"late")
                return self._send(200, b"hello")

            def do_POST(self):
                body = self.rfile.read(int(self.headers.get("content-length", "0")))
                outer.paths.append(self.path)
                if self.path == "/ingest":
                    try:
                        outer.batches.extend(json.loads(body))
                    except ValueError:
                        pass
                else:
                    outer.records.append(body.decode("utf-8", "replace"))
                self._send(204)

        self.srv = ThreadingHTTPServer((bind_host(), 0), H)
        self.srv.daemon_threads = True
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    @property
    def host(self):
        return "%s:%d" % (node_host(), self.srv.server_address[1])

    @property
    def url(self):
        return "http://" + self.host

    def close(self):
        self.srv.shutdown()
        self.srv.server_close()


@pytest.fixture(scope="module")
def sink():
    s = Sink()
    yield s
    s.close()


@pytest.fixture
def app(node):
    name = node.unique("adapt")
    assert node.deploy(name, {"main.luau": PRINTER}, apis=HTTP).status == 201
    return name


def install(node, name, source, config=None, grants=None, **kw):
    body = {"name": name, "port": "telemetry", "source": source, "config": config or {}, "grants": grants or []}
    body.update(kw)
    return node.post("/api/adapters", body)


def remove(node, *names):
    for n in names:
        node.delete("/api/adapters/%s" % n)


def adapters(node):
    return {a["name"]: a for a in node.get("/api/adapters").data["adapters"]}


@pytest.fixture
def names(node):
    made = []
    yield made
    remove(node, *made)


def probe(node, sink, app, names, name, script, config=None, grants=None, wait=None):
    """Install a script that reports through POST /record; fire log traffic; return the first record."""
    names.append(name)
    r = install(node, name, script, dict({"url": sink.url}, **(config or {})), [sink.host] if grants is None else grants)
    assert r.status == 201, r
    sink.records.clear()
    for _ in range(3):
        node.app(app, "/x")
    return until(lambda: sink.records[0] if sink.records else None, wait or 20, 0.3)


REPORT = '''
local adapter = require("neocloud:adapter")
local url = adapter.config():get("url")
local function report(text) pcall(adapter.request, "POST", url .. "/record", tostring(text)) end
'''


@pytest.mark.story("neocloud", "036", ac=1)
@pytest.mark.story("neocloud", "028", ac=3)
def test_an_adapter_installs_receives_batches_and_installing_a_name_again_replaces_it(node, sink, app, names):
    """`POST /api/adapters` ... installs a script with a name, the port `telemetry`, a JSON config and the hosts it may
    reach; installing a name again replaces it. A telemetry adapter written in Luau can be installed and receives
    batches."""
    name = "hook-" + app
    names.append(name)
    r = install(node, name, WEBHOOK, {"url": sink.url + "/ingest"}, [sink.host])
    assert r.status == 201, r
    node.app(app, "/first")
    assert until(lambda: any("tick /first" in str(b.get("message", "")) for b in sink.batches), 25, 0.3), sink.batches[-3:]
    again = install(node, name, WEBHOOK, {"url": sink.url + "/ingest", "token": "t"}, [sink.host])
    assert again.status == 201
    listed = [a for a in node.get("/api/adapters").data["adapters"] if a["name"] == name]
    assert len(listed) == 1 and listed[0]["config"].get("token") == "t"


@pytest.mark.story("neocloud", "036", ac=1)
def test_mcp_can_install_toggle_and_remove_an_adapter(node, names):
    """`POST /api/adapters`, MCP or the Adapters page installs a script (MCP offers tools to install, toggle and remove)."""
    name = node.unique("mcpad")
    names.append(name)
    out = node.mcp("install_adapter", name=name, port="telemetry", source=WEBHOOK, config={"url": "http://127.0.0.1:9/x"}, grants=["127.0.0.1:9"], activate=False)
    assert out["name"] == name and out["active"] is False
    assert node.mcp("set_adapter_active", name=name, active=True)["active"] is True
    assert any(a["name"] == name and a["active"] for a in node.mcp("list_adapters"))
    assert node.mcp("remove_adapter", name=name)["removed"] == name
    assert all(a["name"] != name for a in node.mcp("list_adapters"))


@pytest.mark.story("neocloud", "036", ac=2)
@pytest.mark.parametrize("script", ["return 42", "return {}", "this is not luau (", 'error("fails at load")', 'return { export_batch = 1 }'])
def test_a_script_that_does_not_load_or_export_a_batch_function_is_refused_and_nothing_is_stored(node, script):
    """A script that does not load, or does not return an `export_batch` function, is refused at install and nothing is
    stored."""
    name = node.unique("broken")
    r = install(node, name, script)
    assert r.status == 400 and r.error, r
    assert name not in adapters(node)


@pytest.mark.story("neocloud", "036", ac=3)
def test_an_adapter_can_be_deactivated_activated_and_removed(node, sink, app, names):
    """An installed adapter is active unless installed inactive; it can be deactivated, activated and removed, and every
    node reloads its adapters when that happens."""
    name = "toggle-" + app
    names.append(name)
    assert install(node, name, WEBHOOK, {"url": sink.url + "/ingest"}, [sink.host]).status == 201
    assert adapters(node)[name]["active"] is True
    inactive = node.unique("inactive")
    names.append(inactive)
    assert install(node, inactive, WEBHOOK, {"url": sink.url + "/ingest"}, [sink.host], activate=False).status == 201
    assert adapters(node)[inactive]["active"] is False
    assert node.post("/api/adapters/%s/deactivate" % name).status == 200 and adapters(node)[name]["active"] is False
    time.sleep(2)
    sink.batches.clear()
    node.app(app, "/while-off")
    time.sleep(6)
    assert not any("while-off" in str(b.get("message", "")) for b in sink.batches), "a deactivated adapter delivered"
    assert node.post("/api/adapters/%s/activate" % name).status == 200 and adapters(node)[name]["active"] is True
    node.app(app, "/while-on")
    assert until(lambda: any("while-on" in str(b.get("message", "")) for b in sink.batches), 25, 0.3)
    assert node.delete("/api/adapters/%s" % name).status in (200, 204) and name not in adapters(node)


@pytest.mark.story("neocloud", "036", ac=3)
def test_every_node_reloads_its_adapters(node, node_b, sink, names):
    """...every node reloads its adapters when that happens (a second node delivers log lines after an install)."""
    app = node_b.unique("othernode")
    node.deploy(app, {"main.luau": PRINTER}, apis=HTTP)
    name = "peer-" + app
    names.append(name)
    assert install(node, name, WEBHOOK, {"url": sink.url + "/ingest"}, [sink.host]).status == 201
    assert node_b.app(app, "/warm").status == 200
    time.sleep(2)
    node_b.app(app, "/on-node-b")
    assert until(lambda: any("on-node-b" in str(b.get("message", "")) for b in sink.batches), 25, 0.3), "node b never delivered"


@pytest.mark.story("neocloud", "036", ac=4)
def test_an_adapter_reaches_only_its_granted_hosts(node, sink, app, names):
    """An adapter reaches the network only through `adapter.request`, only to the hosts it was granted (`host` or
    `host:port`)."""
    script = REPORT + '''return { export_batch = function(batch)
  local ok, err = pcall(adapter.request, "GET", "http://localhost:%d/")
  report(ok and "reached" or ("refused: " .. tostring(err)))
  local ok2 = pcall(adapter.request, "GET", "http://example.com/")
  report(ok2 and "reached-example" or "refused-example")
end }''' % sink.srv.server_address[1]
    first = probe(node, sink, app, names, "granted-" + app, script)
    assert first is not None
    assert first.startswith("refused") or first == "reached"  # `localhost` is not `127.0.0.1`: judged by the answer below
    seen = until(lambda: "refused-example" in sink.records, 10, 0.3)
    assert seen, sink.records
    assert "reached-example" not in sink.records
    # a host-only grant reaches any port of that host
    names.append("hostonly-" + app)
    assert install(node, "hostonly-" + app, REPORT + 'return { export_batch = function() report("hostonly") end }', {"url": sink.url}, [node_host()]).status == 201
    sink.records.clear()
    node.app(app, "/y")
    assert until(lambda: "hostonly" in sink.records, 20, 0.3)


@pytest.mark.story("neocloud", "036", ac=4)
def test_an_adapter_follows_no_redirects_and_reads_at_most_8_mib_and_has_a_timeout(node, sink, app, names):
    """...follows no redirects, reads at most 8 MiB of an answer and waits 10 s by default (0.1 to 60 s)."""
    script = REPORT + '''return { export_batch = function(batch)
  local r = adapter.request("GET", url .. "/redirect")
  report("redirect:" .. tostring(r.status))
  local ok, err = pcall(adapter.request, "GET", url .. "/big")
  report("big:" .. (ok and "ok" or "refused"))
  local ok2 = pcall(adapter.request, "GET", url .. "/slow", nil, { timeout = 0.5 })
  report("slow:" .. (ok2 and "waited" or "timed-out"))
  local ok3 = pcall(adapter.request, "GET", url .. "/", nil, { timeout = 0.01 })
  report("tiny:" .. (ok3 and "accepted" or "refused"))
  local ok4 = pcall(adapter.request, "GET", url .. "/", nil, { timeout = 61 })
  report("huge:" .. (ok4 and "accepted" or "refused"))
end }'''
    probe(node, sink, app, names, "limits-" + app, script)
    assert until(lambda: "huge:refused" in sink.records or "huge:accepted" in sink.records, 25, 0.3), sink.records
    got = set(sink.records)
    assert "redirect:302" in got, got
    assert "big:refused" in got, "an answer over 8 MiB is refused"
    assert "slow:timed-out" in got
    assert {"tiny:refused", "tiny:accepted"} & got and {"huge:refused", "huge:accepted"} & got, "out-of-range timeouts are clamped or refused, never hang"
    assert "/final" not in sink.paths, "a redirect was followed"


@pytest.mark.story("neocloud", "036", ac=5)
def test_an_adapter_can_require_only_a_short_fixed_list_of_modules(node, sink, app, names):
    """An adapter runs on its own sandboxed VM ... and can require only a short fixed list of modules (`@neoc/time`,
    `@neoc/json`, `@neoc/base64`, `@neoc/chrono`, `@neoc/compress`, `@neoc/crypto`, `@neoc/hash`, `@neoc/hex`, `@neoc/hmac`, `@neoc/random`,
    `@neoc/text`, `@neoc/url`, `neocloud:adapter`)."""
    allowed = ["@neoc/time", "@neoc/json", "@neoc/base64", "@neoc/chrono", "@neoc/compress", "@neoc/crypto", "@neoc/hash", "@neoc/hex", "@neoc/hmac",
               "@neoc/random", "@neoc/text", "@neoc/url", "neocloud:adapter"]
    denied = ["neocloud:kv", "neocloud:sql", "neocloud:http", "@neoc/http", "@neoc/regex", "@neoc/csv", "@neoc/io", "@neoc/fs", "@neoc/websocket"]
    script = REPORT + 'return { export_batch = function()\n  for _, m in ipairs(%s) do local ok = pcall(require, m) report((ok and "yes:" or "no:") .. m) end\nend }' % (
        "{" + ", ".join(json.dumps(m) for m in allowed + denied) + "}")
    probe(node, sink, app, names, "mods-" + app, script)
    assert until(lambda: "no:" + denied[-1] in sink.records, 25, 0.3), sink.records
    for m in allowed:
        assert "yes:" + m in sink.records, (m, sink.records)
    for m in denied:
        assert "no:" + m in sink.records, (m, sink.records)


@pytest.mark.story("neocloud", "036", ac=5)
def test_an_adapter_batch_has_a_10_second_budget_and_a_64_mib_heap(node, sink, app, names):
    """...a 10 s budget per batch and a 64 MiB heap."""
    heap = REPORT + 'return { export_batch = function() local t = {} for i = 1, 1e8 do t[i] = string.rep("x", 1024) .. i end report("heap-not-stopped") end }'
    names.append("heap-" + app)
    assert install(node, "heap-" + app, heap, {"url": sink.url}, [sink.host]).status == 201
    sink.records.clear()
    node.app(app, "/z")
    time.sleep(8)
    assert "heap-not-stopped" not in sink.records
    assert node.get("/api/apps/%s/logs" % app).status == 200 and node.app(app, "/after").text == "ok", "logging and apps carry on"
    remove(node, "heap-" + app)
    loop = REPORT + 'return { export_batch = function() report("loop-started") while true do end end }'
    names.append("loop-" + app)
    assert install(node, "loop-" + app, loop, {"url": sink.url}, [sink.host]).status == 201
    sink.records.clear()
    node.app(app, "/z")
    assert until(lambda: "loop-started" in sink.records, 15, 0.3)
    began = time.time()
    assert until(lambda: "time budget" in node.log or "budget" in node.log.lower(), 20, 0.5), node.log[-600:]
    assert time.time() - began < 20


@pytest.mark.story("neocloud", "036", ac=6)
def test_a_failed_batch_is_logged_on_the_node_and_dropped_without_hurting_the_others(node, sink, app, names):
    """A batch an adapter fails is logged on that node and dropped; other adapters and the app logs are not affected."""
    bad = "bad-" + app
    good = "good-" + app
    names += [bad, good]
    assert install(node, bad, 'return { export_batch = function() error("this adapter always fails") end }').status == 201
    assert install(node, good, WEBHOOK, {"url": sink.url + "/ingest"}, [sink.host]).status == 201
    node.app(app, "/survives")
    assert until(lambda: any("survives" in str(b.get("message", "")) for b in sink.batches), 25, 0.3), "the good adapter received nothing"
    assert until(lambda: "this adapter always fails" in node.log, 15, 0.3), node.log[-600:]
    assert node.wait_log(app, "tick /survives"), "the app's own logs are unaffected"


@pytest.mark.story("neocloud", "036", ac=7)
def test_exclude_apps_keeps_the_listed_apps_out_of_the_batches(node, sink, names):
    """`config.exclude_apps` keeps the listed apps out of the batches, so a sink's own destination cannot feed on itself."""
    kept, quiet = node.unique("kept"), node.unique("quiet")
    for a in (kept, quiet):
        node.deploy(a, {"main.luau": PRINTER}, apis=HTTP)
    name = "excl-" + kept
    names.append(name)
    assert install(node, name, WEBHOOK, {"url": sink.url + "/ingest", "exclude_apps": [quiet]}, [sink.host]).status == 201
    sink.batches.clear()
    node.app(quiet, "/from-quiet")
    node.app(kept, "/from-kept")
    assert until(lambda: any("from-kept" in str(b.get("message", "")) for b in sink.batches), 25, 0.3)
    time.sleep(3)
    assert not any("from-quiet" in str(b.get("message", "")) for b in sink.batches)


@pytest.mark.story("neocloud", "036", ac=8)
def test_the_adapters_page_lists_name_port_hosts_size_install_time_and_state(node, sink, names):
    """The Adapters page lists each adapter's name, port, granted hosts, size, install time and state."""
    name = node.unique("listed")
    names.append(name)
    assert install(node, name, WEBHOOK, {"url": sink.url + "/ingest"}, [sink.host]).status == 201
    a = adapters(node)[name]
    assert a["port"] == "telemetry" and a["grants"] == [sink.host]
    assert a["active"] is True and a["bytes"] == len(WEBHOOK.encode())
    assert a["installed_at"] > 1_700_000_000 and a["sha256"]
    assert [x["name"] for x in node.mcp("list_adapters")] .count(name) == 1


@pytest.mark.story("neocloud", "036", ac=1)
def test_an_adapter_script_is_at_most_1_mib_and_the_only_port_is_telemetry(node):
    """(the script is at most 1 MiB; `telemetry` is the only port accepted in this version)"""
    big = install(node, node.unique("huge"), "return { export_batch = function() end }\n--" + "x" * (1024 * 1024 + 10))
    assert big.status in (400, 413), big
    other = install(node, node.unique("otherport"), "return { export_batch = function() end }", port="traces")
    assert other.status in (400, 422), other

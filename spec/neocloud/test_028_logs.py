"""Story 028: See an app's logs and send them elsewhere (the adapter half is in test_036_adapters.py)."""
import subprocess
import threading
import time

import pytest

from harness import target
from neocloud.helpers import HTTP, app_archive, clean_env, echo_app, release_of, routed, until

STORY = "028"
PRINTER = routed('''
  if req.path == "/print" then print("printed " .. req.path) return "ok" end
  if req.path == "/warn" then require("lib:log").new({}):warn("a warning from the app") return "ok" end
  if req.path == "/long" then print(string.rep("x", 20000)) return "ok" end
  if req.path == "/boom" then error("boom") end''', 'local _ = 0')
APIS = HTTP + ["lib:log"]


@pytest.fixture(scope="module")
def app(node):
    name = node.unique("logs")
    assert node.deploy(name, {"main.luau": PRINTER}, apis=APIS).status == 201
    return name


@pytest.mark.story("neocloud", STORY, ac=1)
def test_the_logs_command_prints_the_newest_lines_and_follows(node, app):
    """`neocloud logs <app> -f` streams that app's logs."""
    node.app(app, "/print")
    assert node.wait_log(app, "printed /print")
    out = node.cli("logs", app)
    assert out.returncode == 0 and "printed /print" in out.stdout
    proc = subprocess.Popen([str(node.binary), "logs", app, "-f", "--url", node.url], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            universal_newlines=True, env=clean_env(), bufsize=1)
    seen = []
    threading.Thread(target=lambda: [seen.append(l) for l in proc.stdout], daemon=True).start()
    try:
        time.sleep(1.5)
        node.app(app, "/warn")
        assert until(lambda: any("a warning from the app" in l for l in seen), 10), seen
    finally:
        proc.terminate()
        proc.wait(10)


@pytest.mark.story("neocloud", STORY, ac=2)
def test_deploys_rollbacks_and_dead_letters_are_logged_for_the_app(node):
    """Deploys, rollbacks, dead letters, failed cron runs and each catalog step are logged for the app."""
    name = node.unique("events")
    code = routed('return "x"', 'require("neocloud:queue").on_message("q", function() error("bad message") end)')
    a = node.deploy(name, {"main.luau": code}, apis=HTTP + ["neocloud:queue"], queues={"q": {"max_retries": 0}}).data["revision"]
    b = node.deploy(name, {"main.luau": code + "\n-- b"}, apis=HTTP + ["neocloud:queue"], queues={"q": {"max_retries": 0}}).data["revision"]
    node.post("/api/apps/%s/rollback" % name, {"revision": a})
    node.post("/api/apps/%s/queues/q/messages" % name, {"body": {"x": 1}})
    node.post("/api/apps/%s/grants/lib:json" % name)
    assert node.wait_log(name, r"deployed %s" % a[:8]) and node.wait_log(name, r"deployed %s" % b[:8])
    assert node.wait_log(name, r"%s" % a[:8] + r".*roll|roll.*%s" % a[:8])
    assert node.wait_log(name, r"dead", timeout=20), node.log_text(name)
    assert node.wait_log(name, r"added to the grants: lib:json")
    assert node.wait_log(name, r"loaded [0-9a-f]{8} on this node")


@pytest.mark.story("neocloud", STORY, ac=2)
def test_each_catalog_step_is_logged_for_the_app(source_node, hosts):
    """...each catalog step (found, downloaded, held, accepted, deployed, loaded) is logged for the app."""
    hosts.publish("v1.0.0", {"cat-1.0.0.tar.gz": app_archive("v1.0.0")})
    app = source_node.unique("catlog")
    source_node.put("/api/apps/%s/source" % app, {"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps", "asset": "cat-*"})
    source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % app)
    source_node.app(app)
    for pattern in (r"found release v1\.0\.0", r"downloaded the archive of release v1\.0\.0", r"waits for approval",
                    r"deployed [0-9a-f]{8} \(accepted release v1\.0\.0\)", r"loaded [0-9a-f]{8} on this node"):
        assert source_node.wait_log(app, pattern), (pattern, source_node.log_text(app))


@pytest.mark.story("neocloud", STORY, ac=4)
def test_secret_values_are_never_logged(node, app, fresh_node):
    """Secret values are never logged (the platform never writes one)."""
    value = "TOPSECRET-VALUE-9f3a"
    node.put("/api/apps/%s/secrets/K" % app, {"value": value})
    node.put("/api/apps/%s/secrets/K" % app, {"value": value + "2"})
    node.delete("/api/apps/%s/secrets/K" % app)
    node.cli("secret", "set", app, "CLI_K", value)
    node.app(app, "/boom")
    time.sleep(2)
    assert node.wait_log(app, "boom", level="error")
    assert value not in node.log_text(app, limit="1000"), "the app's log has a secret value"
    assert value not in node.log, "the node's own output has a secret value"


@pytest.mark.story("neocloud", STORY, ac=5)
def test_logs_can_be_filtered_by_level_and_by_position(node, app):
    """Logs ... can be filtered by level (matching exactly one level)."""
    node.app(app, "/print")
    node.app(app, "/warn")
    node.app(app, "/boom")
    assert node.wait_log(app, "boom", level="error")
    warns = node.logs(app, level="warn", limit="200")
    assert warns and all(l["level"] == "warn" for l in warns)
    errors = node.logs(app, level="error", limit="200")
    assert errors and all(l["level"] == "error" for l in errors)
    everything = node.logs(app, limit="1000")
    assert {"info", "warn", "error"} <= {l["level"] for l in everything}
    first = everything[0]["id"]
    after = node.logs(app, after=str(first), limit="1000")
    assert all(l["id"] > first for l in after) and len(after) == len(everything) - 1
    assert len(node.logs(app, limit="2")) == 2 and len(node.logs(app, limit="99999")) <= 1000


@pytest.mark.story("neocloud", STORY, ac=5)
def test_logs_are_kept_for_seven_days(fresh_node):
    """The sweeper removes entries older than seven days while keeping more recent entries."""
    if not target.is_docker():
        pytest.skip("The retention check backdates its own fixture rows in a disposable Compose database")
    node = fresh_node("spec-log-retention")
    app = node.unique("retained")
    source = routed('print(req.path) return "logged"', "")
    assert node.deploy(app, {"main.luau": source}, apis=HTTP).status == 201
    for path in ("/older-than-seven-days", "/within-seven-days"):
        assert node.app(app, path).text == "logged"
        assert node.wait_log(app, path)
    node.stop()
    for path, age in (("/older-than-seven-days", "7 days 1 hour"), ("/within-seven-days", "6 days 23 hours")):
        assert node.stack.psql(
            f"UPDATE logs SET at = now() - interval '{age}' WHERE app = '{app}' AND message = '{path}'"
        ) == "UPDATE 1"
    node.start()
    assert until(lambda: node.stack.psql(
        f"SELECT count(*) FROM logs WHERE app = '{app}' AND message = '/older-than-seven-days'"
    ) == "0", 40)
    messages = {line["message"] for line in node.logs(app)}
    assert "/within-seven-days" in messages and "/older-than-seven-days" not in messages


@pytest.mark.story("neocloud", STORY, ac=6)
def test_a_log_line_is_cut_at_8192_bytes(node, app):
    """A log line is cut at 8,192 bytes; delivery is best-effort and is never on a request's path."""
    began = time.time()
    r = node.app(app, "/long")
    assert r.text == "ok" and time.time() - began < 2, "a request never waits for log delivery"
    line = node.wait_log(app, "xxxxxxxx")
    assert line is not None
    assert 8000 < len(line.encode()) <= 8192 + 16, len(line.encode())

"""Story 037: Check that a node is healthy, and the control API's token."""
import os
import re
import signal
import time

import pytest

from harness import target
from neocloud.helpers import HTTP, Node, echo_app, until

STORY = "037"
# every control route of design 002 (method, path)
GUARDED = [
    ("GET", "/api/platform"), ("GET", "/api/cluster"), ("GET", "/api/apps"), ("GET", "/api/projects"), ("GET", "/api/templates"),
    ("POST", "/api/apps/x/init"), ("GET", "/api/apps/x/deployments"), ("POST", "/api/apps/x/deployments"), ("GET", "/api/apps/x/deployments/abc"),
    ("POST", "/api/apps/x/rollback"), ("POST", "/api/apps/x/invoke"), ("GET", "/api/apps/x/grants"), ("PUT", "/api/apps/x/grants"),
    ("POST", "/api/apps/x/grants"), ("GET", "/api/apps/x/grants-history"), ("POST", "/api/apps/x/grants/lib:json"),
    ("DELETE", "/api/apps/x/grants/lib:json"), ("GET", "/api/apps/x/secrets"), ("PUT", "/api/apps/x/secrets/S"), ("DELETE", "/api/apps/x/secrets/S"),
    ("GET", "/api/apps/x/kv"), ("POST", "/api/apps/x/sql"), ("GET", "/api/apps/x/logs"), ("GET", "/api/apps/x/queues"),
    ("POST", "/api/apps/x/queues/q/messages"), ("POST", "/api/apps/x/dead-letters/redrive"), ("GET", "/api/sources"),
    ("GET", "/api/apps/x/source"), ("PUT", "/api/apps/x/source"), ("DELETE", "/api/apps/x/source"), ("POST", "/api/apps/x/source/sync"),
    ("POST", "/api/apps/x/source/releases/v1/deploy"), ("GET", "/api/adapters"), ("POST", "/api/adapters"), ("DELETE", "/api/adapters/a"),
    ("POST", "/api/adapters/a/activate"), ("POST", "/mcp"),
]


@pytest.mark.story("neocloud", STORY, ac=1)
def test_healthz_answers_200_with_the_node_name_and_needs_no_token(auth_node):
    """`GET /api/healthz` answers 200 with the node's name when Postgres answers ... and needs no token."""
    r = auth_node.get("/api/healthz", token=None)
    assert r.status == 200 and r.data["ok"] is True and r.data["node"] == "spec-auth", r


@pytest.mark.story("neocloud", STORY, ac=1)
def test_healthz_answers_503_when_postgres_does_not(neocloud_bin, tmp_path):
    """...and 503 `postgres: …` when it does not."""
    n = Node(neocloud_bin, tmp_path, "spec-sick").start()
    try:
        if target.is_docker():
            n.break_database()  # the stack's Postgres service stops
        else:
            pid = int((n.data_dir / "postgres" / "postmaster.pid").read_text().split("\n")[0])
            os.kill(pid, signal.SIGKILL)
        r = until(lambda: (lambda x: x if x.status == 503 else None)(n.get("/api/healthz", token=None)), 40, 0.5)
        assert r is not None, n.get("/api/healthz", token=None)
        assert str(r.error).startswith("postgres:"), r
    finally:
        n.stop()


@pytest.mark.story("neocloud", STORY, ac=2)
def test_platform_reports_adapters_modules_limits_and_security(node, auth_node, fresh_node):
    """`GET /api/platform` reports the node's adapters per port, the modules on offer (platform, library, native), its
    limits and whether the API needs a token and secrets are encrypted."""
    p = node.get("/api/platform").data
    assert p["node"] == "spec-a"
    assert {"store", "kv", "sql", "cache", "queue", "secrets", "bundles", "source", "telemetry"} <= set(p["adapters"])
    assert set(p["modules"]) == {"platform", "library", "native"} and "neocloud:http" in p["modules"]["platform"]
    assert set(p["limits"]) == {"call_budget_ms", "vm_memory_mb", "pool_size", "idle_evict_secs", "bundle_bytes"}
    assert p["security"] == {"api_token": False, "secrets_encrypted": not target.is_docker()}  # a single node makes its own key
    assert auth_node.get("/api/platform").data["security"]["api_token"] is True
    keyed = fresh_node("spec-keyed3", args=["--cluster-key", "spec-cluster-key-0123456789"])
    assert keyed.get("/api/platform").data["security"]["secrets_encrypted"] is True
    assert node.mcp("platform_info")["adapters"]["cache"] == "postgres"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_node_beyond_loopback_without_a_key_or_token_warns_at_start_and_still_starts(neocloud_bin, tmp_path):
    """A node that listens beyond the loopback address logs a warning at start when it has no API token (the control API
    and MCP are open); a cluster node with no cluster key (secrets stored as plain text) warns, loudly, whatever it listens on."""
    n = Node(neocloud_bin, tmp_path, "spec-wide", listen_host="0.0.0.0").start()
    try:
        log = re.sub(r"\x1b\[[0-9;]*m", "", n.log).lower()
        if target.is_docker():  # a stack's nodes share a Postgres: a cluster, which must be given a key
            assert re.search(r"warn.*no cluster key.*unencrypted", log), log[-800:]
        else:
            assert "no cluster key" not in log, "a single node makes its own key: " + log[-800:]
        assert re.search(r"warn.*no api token.*unauthenticated", log), log[-800:]
        assert n.get("/api/healthz", token=None).status == 200, "it still starts"
    finally:
        n.stop()


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_loopback_node_does_not_warn(node):
    """...only a node beyond loopback warns."""
    if target.is_docker():
        pytest.skip("docker target: a container's node always listens beyond loopback (0.0.0.0, to be reachable), so it warns, rightly")
    log = node.log.lower()
    assert "cluster key" not in log and "api token" not in log, node.log[-800:]


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_console_and_its_files_are_served_without_a_token(auth_node):
    """The console and its files are served without a token."""
    page = auth_node.get("/console/", token=None)
    assert page.status == 200 and "<title>NeoCloud</title>" in page.text
    assert auth_node.get("/console", token=None).status in (301, 308)
    assert auth_node.get("/apps/nothing/", token=None).status == 404, "apps are outside the guard"


@pytest.mark.story("neocloud", STORY, ac=4)
@pytest.mark.parametrize("method,path", GUARDED)
def test_every_control_route_and_mcp_require_the_token_when_one_is_set(auth_node, method, path):
    """...every control API route and MCP require the token when one is set."""
    n = auth_node
    r = n.request(method, path, token=None, json_body={} if method in ("POST", "PUT") else None)
    assert r.status == 401, (method, path, r)
    r = n.request(method, path, token="wrong-token", json_body={} if method in ("POST", "PUT") else None)
    assert r.status == 401, (method, path, r)


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_right_token_works_and_webhooks_use_their_own_secret(auth_node):
    """...with the token a request is served; webhooks use their own secret URL, not the bearer token."""
    assert auth_node.get("/api/apps").status == 200
    assert auth_node.deploy("auth-app").status == 201
    assert auth_node.app("auth-app").status == 200
    assert auth_node.post("/api/webhooks/auth-app/%s" % ("0" * 64), json_body={}, token=None).status == 404


@pytest.mark.story("neocloud", STORY, ac=4)
def test_without_a_token_the_control_api_is_open(node):
    """(open question 12: with no token set the whole control surface is open)."""
    assert node.get("/api/apps", token=None).status == 200
    assert node.rpc("tools/list", token=None).status == 200

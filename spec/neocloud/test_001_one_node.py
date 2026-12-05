"""Story 001: Run one node with no external services."""
import os
from pathlib import Path
import signal
import socket
import subprocess
import time

import pytest

from harness import target
from neocloud.helpers import HTTP, Node, clean_env, free_port, routed, until

STORY = "001"

STATE_APP = routed('''
  local kv = require("neocloud:kv")
  local sql = require("neocloud:sql")
  local env = require("neocloud:env")
  if req.path == "/seed" then
    kv.put("k", { v = 1 })
    sql.exec("CREATE TABLE IF NOT EXISTS t (v int)")
    sql.exec("INSERT INTO t VALUES (7)")
    return "seeded"
  elseif req.path == "/read" then
    local out = json.object()
    out:set("kv", kv.get("k"))
    out:set("sql", sql.query("SELECT v FROM t"))
    out:set("secret", env.get("S"))
    return out
  end''', 'local json = require("lib:json")')


@pytest.mark.story("neocloud", STORY, ac=1)
def test_node_answers_on_every_surface_within_the_start_bounds(fresh_node):
    """`neocloud serve` with no database setting starts a node whose console, API, MCP and apps answer ... within 60
    seconds of a first start and within 5 seconds of later starts (the default address 127.0.0.1:8080 is a
    developer's own node here, so a free port stands in)."""
    began = time.time()
    n = fresh_node("spec-start")
    first = time.time() - began
    assert first < 60, "first start took %.1f s" % first
    n.deploy("hello")
    n.stop()
    began = time.time()
    n.start(timeout=30)
    later = time.time() - began
    assert later < 5, "a later start took %.1f s" % later
    assert n.get("/console/", token=None).status == 200
    assert n.get("/api/apps").status == 200
    assert n.rpc("tools/list").status == 200
    assert n.app("hello").status == 200


@pytest.mark.story("neocloud", STORY, ac=1)
def test_default_listen_address_is_loopback_8080(neocloud_bin):
    """...answer on the default address (`127.0.0.1:8080`): the default is shown by --help."""
    out = subprocess.run([str(neocloud_bin), "serve", "--help"], stdout=subprocess.PIPE, universal_newlines=True).stdout
    assert "127.0.0.1:8080" in out


@pytest.mark.story("neocloud", STORY, ac=2)
def test_first_start_downloads_the_database_server_once(fresh_node, tmp_path):
    """Install into an empty cache, then start another node from the same cache with the network proxy unavailable."""
    if target.is_docker() or not os.environ.get("NEOCLOUD_SPEC_COLD_EMBEDDED"):
        pytest.skip("Needs the local embedded target with a fresh cache and network for the first install")
    if os.environ.get("NEOC_FEATURE_EMBEDDED_HOME_ISOLATED") == "1":
        # The benchmark creates this home per round, then the normal starts
        # and dev mode reuse the release archive populated by this check.
        cache = Path.home() / ".neocloud/postgres-server"
    else:
        cache = tmp_path / "empty-postgres-server-cache"
    assert not cache.exists()
    download_env = {"NEOCLOUD_POSTGRES_DIR": str(cache)}
    if token := os.getenv("GITHUB_TOKEN"):
        download_env["GITHUB_TOKEN"] = token
    began = time.monotonic()
    first = fresh_node("spec-cold-embedded", env=download_env)
    assert time.monotonic() - began < 60
    assert first.healthz().status == 200
    binary, = sorted(cache.rglob("bin/postgres"))
    installed = binary.stat()
    assert installed.st_size > 0
    first.stop()

    # Reject HTTP(S) egress on both common proxy settings, but let the parent
    # test driver and the node use their normal loopback sockets.
    proxy = "http://127.0.0.1:1"
    blocked = dict(HTTP_PROXY=proxy, HTTPS_PROXY=proxy, ALL_PROXY=proxy,
                   http_proxy=proxy, https_proxy=proxy, all_proxy=proxy, NO_PROXY="", no_proxy="")
    warm = fresh_node("spec-reused-embedded", env={"NEOCLOUD_POSTGRES_DIR": str(cache), **blocked})
    assert warm.healthz().status == 200
    assert binary.stat().st_mtime_ns == installed.st_mtime_ns
    assert binary.stat().st_size == installed.st_size


@pytest.mark.story("neocloud", STORY, ac=3)
def test_state_survives_a_restart(fresh_node):
    """State survives a restart: an app deployed before the node stopped serves again after it starts, with its KV, SQL
    data and secrets."""
    n = fresh_node("spec-state")
    assert n.deploy("keeper", {"main.luau": STATE_APP}, apis=HTTP + ["neocloud:kv", "neocloud:sql", "neocloud:env", "lib:json"]).status == 201
    assert n.put("/api/apps/keeper/secrets/S", {"value": "shh"}).status in (200, 204)
    assert n.app("keeper", "/seed").data == "seeded"
    n.restart()
    r = n.wait_app("keeper", lambda r: r.status == 200, "/read", timeout=20)
    assert r is not None, n.app("keeper", "/read")
    assert r.data["kv"] == {"v": 1}
    assert r.data["sql"] == [{"v": 7}]
    assert r.data["secret"] == "shh"


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_setting_is_a_flag_or_an_environment_variable_and_empty_means_unset(neocloud_bin, tmp_path):
    """Every setting can be given as a flag or as an environment variable, and an empty value means unset (text
    settings: an empty API token leaves the API open, an empty database URL means the embedded Postgres)."""
    env = {"NEOCLOUD_NODE": "from-the-environment", "NEOCLOUD_IDLE_EVICT_SECS": "77", "NEOCLOUD_API_TOKEN": "",
           "NEOCLOUD_DATABASE_URL": "", "NEOCLOUD_VALKEY_URL": "", "NEOCLOUD_KAFKA_BROKERS": "", "NEOCLOUD_CLUSTER_KEY": ""}
    if target.is_docker():
        env.pop("NEOCLOUD_DATABASE_URL")  # empty would mean the embedded Postgres; the stack's node uses the stack's database
    n = Node(neocloud_bin, tmp_path, "unused", name_flag=False, args=["--pool-size", "3"], env=env)
    try:
        n.start()
        p = n.get("/api/platform", token=None)
        assert p.data["node"] == "from-the-environment"
        assert p.data["limits"]["pool_size"] == 3
        assert p.data["limits"]["idle_evict_secs"] == 77
        assert p.data["security"]["api_token"] is False
        assert p.data["security"]["secrets_encrypted"] is (not target.is_docker()), "a single node makes its own key"
        assert p.data["adapters"]["cache"] == "postgres" and p.data["adapters"]["queue"] == "postgres"
    finally:
        n.stop()


@pytest.mark.story("neocloud", STORY, ac=4)
def test_an_empty_numeric_setting_means_unset(neocloud_bin, tmp_path):
    """...an empty value means unset: numeric and path settings (an empty NEOCLOUD_POOL_SIZE) too."""
    env = {"NEOCLOUD_POOL_SIZE": "", "NEOCLOUD_DATA_DIR": ""}
    if target.is_docker():
        env.pop("NEOCLOUD_DATA_DIR")  # the harness passes the container's own --data-dir flag
    n = Node(neocloud_bin, tmp_path, "emptynum", env=env)
    try:
        n.start(timeout=60)
        assert n.get("/api/platform").data["limits"]["pool_size"] == 2
    finally:
        n.stop()


@pytest.mark.story("neocloud", STORY, ac=5)
@pytest.mark.parametrize("sig", [signal.SIGTERM, signal.SIGINT], ids=lambda sig: str(int(sig)))
def test_a_node_stops_on_a_signal_and_stops_its_database(neocloud_bin, tmp_path, sig):
    """A node can be stopped with Ctrl-C or SIGTERM and stops its embedded database with it."""
    if target.is_docker():
        pytest.skip("docker target: the stack's Postgres is a service of its own; the embedded database is the local target's")
    n = Node(neocloud_bin, tmp_path, "spec-stop-%d" % sig)
    n.start()
    pg_port = int((n.data_dir / "postgres" / "postmaster.pid").read_text().split("\n")[3])
    assert socket.socket().connect_ex(("127.0.0.1", pg_port)) == 0
    n.proc.send_signal(sig)
    n.proc.wait(30)
    assert until(lambda: socket.socket().connect_ex(("127.0.0.1", pg_port)) != 0, 15), "the embedded database still listens"
    assert socket.socket().connect_ex(("127.0.0.1", n.port)) != 0

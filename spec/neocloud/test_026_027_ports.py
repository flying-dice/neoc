"""Stories 026 and 027: the cache port and its Valkey adapter, queues and their Kafka adapter.

Valkey and Kafka are separate services: set NEOCLOUD_SPEC_VALKEY_URL / NEOCLOUD_SPEC_KAFKA_BROKERS to run the tests that
need them (docker compose -f crates/neocloud/compose.valkey.yaml / compose.kafka.yaml start them); otherwise they skip."""
import json
import os
import subprocess
import time

import pytest

from neocloud.helpers import CRATE, HTTP, clean_env, echo_app, routed, until

VALKEY = os.environ.get("NEOCLOUD_SPEC_VALKEY_URL")
KAFKA = os.environ.get("NEOCLOUD_SPEC_KAFKA_BROKERS")
GOLDEN = CRATE / "scripts" / "conformance.golden.json"


def conformance(node, tmp_path, binary):
    app = "conformance"
    subprocess.run([str(binary), "init", str(tmp_path / app), "-t", "conformance"], check=True, env=clean_env({"HOME": str(tmp_path)}),
                   stdout=subprocess.PIPE)
    assert node.cli("deploy", str(tmp_path / app), "--grant-declared").returncode == 0
    node.wait_app(app, lambda r: r.status == 200, "/?run=warm")
    import time
    result = node.app(app, "/?run=c%d" % int(time.time() * 1000)).data
    expected = json.loads(GOLDEN.read_text())
    diffs = [(e[0], e[1], r[1]) for e, r in zip(expected, result) if e[1] != r[1]]
    return expected, result, diffs


@pytest.mark.story("neocloud", "026", ac=1)
def test_the_cache_works_on_postgres_by_default(node, tmp_path):
    """The cache works on Postgres by default (and on Valkey when a Valkey URL is configured, with the same results)."""
    cache = node.get("/api/platform").data["adapters"]["cache"]
    assert cache == "postgres"
    app = node.unique("cache")
    code = routed('''
      cache.set("greeting", "hello", { ex = 60 })
      local n = cache.incr("counter")
      return { greeting = cache.get("greeting"), counter = n }''', 'local cache = require("neocloud:cache")')
    assert node.deploy(app, {"main.luau": code}, apis=HTTP + ["neocloud:cache"]).status == 201
    first = node.app(app).data
    assert first["greeting"] == "hello" and node.app(app).data["counter"] == first["counter"] + 1


@pytest.mark.story("neocloud", "026", ac=2)
def test_the_conformance_suite_passes_on_postgres(node, tmp_path, neocloud_bin):
    """A conformance suite passes against both (here against the Postgres cache: every recorded command matches)."""
    expected, result, diffs = conformance(node, tmp_path, neocloud_bin)
    assert len(result) == len(expected) >= 40, (len(result), len(expected))
    assert diffs == [], diffs


@pytest.mark.story("neocloud", "026", ac=1)
@pytest.mark.skipif(not VALKEY, reason="needs a Valkey service: set NEOCLOUD_SPEC_VALKEY_URL (compose.valkey.yaml)")
def test_the_cache_works_on_valkey_with_the_same_results(neocloud_bin, scratch, tmp_path):
    """...and on Valkey when a Valkey URL is configured, with the same results."""
    from neocloud.helpers import Node
    n = Node(neocloud_bin, scratch, "spec-valkey", args=["--valkey-url", VALKEY]).start()
    try:
        assert n.get("/api/platform").data["adapters"]["cache"] == "valkey"
        expected, result, diffs = conformance(n, tmp_path, neocloud_bin)
        assert diffs == [], diffs
    finally:
        n.stop()


@pytest.mark.story("neocloud", "026", ac=3)
def test_platform_and_mcp_report_the_active_cache_adapter(node):
    """`GET /api/platform` and MCP `platform_info` report which adapter is active."""
    assert node.get("/api/platform").data["adapters"]["cache"] == "postgres"
    assert node.mcp("platform_info")["adapters"]["cache"] == "postgres"


@pytest.mark.story("neocloud", "026", ac=4)
@pytest.mark.skipif(not VALKEY, reason="needs a Valkey service: set NEOCLOUD_SPEC_VALKEY_URL (compose.valkey.yaml)")
def test_switching_the_cache_starts_it_empty(neocloud_bin, scratch):
    """Switching the cache starts it empty: nothing is copied between the two."""
    from neocloud.helpers import Node
    code = routed('if req.path == "/set" then require("neocloud:cache").set("k", "v") return "ok" end\n'
                  'return tostring(require("neocloud:cache").get("k"))', "")
    n = Node(neocloud_bin, scratch, "spec-switch")
    n.start()
    n.deploy("sw", {"main.luau": code}, apis=HTTP + ["neocloud:cache"])
    n.app("sw", "/set")
    assert n.app("sw", "/get").text == "v"
    n.stop()
    n.extra_args = ["--valkey-url", VALKEY]
    n.start()
    try:
        assert n.wait_app("sw", lambda r: r.status == 200, "/get").text == "nil"
    finally:
        n.stop()


@pytest.mark.story("neocloud", "027", ac=1)
@pytest.mark.skipif(not KAFKA, reason="needs a Kafka-compatible broker: set NEOCLOUD_SPEC_KAFKA_BROKERS (compose.kafka.yaml)")
def test_queue_sends_and_handlers_work_on_kafka_with_delays_and_dead_letters(neocloud_bin, scratch):
    """With a broker list configured, queue sends and handlers work as before with delays and dead letters."""
    from neocloud.helpers import Node
    n = Node(neocloud_bin, scratch, "spec-kafka", args=["--kafka-brokers", KAFKA]).start()
    try:
        assert n.get("/api/platform").data["adapters"]["queue"] == "kafka"
        code = routed('return require("neocloud:kv").list({ prefix = "job:" })', '''
local kv = require("neocloud:kv")
require("neocloud:queue").on_message("jobs", function(m) if m:body():get("task") == "fail" then error("no") end kv.put("job:" .. m:body():get("task"), 1) end)''')
        n.deploy("kq", {"main.luau": code}, apis=HTTP + ["neocloud:kv", "neocloud:queue"], queues={"jobs": {"max_retries": 1}})
        n.post("/api/apps/kq/queues/jobs/messages", {"body": {"task": "ok"}})
        n.post("/api/apps/kq/queues/jobs/messages", {"body": {"task": "fail"}})
        assert until(lambda: n.app("kq").data, 30)
        assert until(lambda: n.get("/api/apps/kq/queues").data["dead_letters"], 40)
    finally:
        n.stop()


@pytest.mark.story("neocloud", "027", ac=2)
@pytest.mark.skip(reason="needs a Kafka-compatible broker whose log can be replaced under a stored offset (a fresh broker on an old database); not available black box here")
def test_a_broker_log_older_or_newer_than_the_stored_offsets_is_rewound():
    """A broker with a log older or newer than the stored offsets is detected and rewound, and queues keep delivering."""


@pytest.mark.story("neocloud", "027", ac=3)
@pytest.mark.skipif(not KAFKA, reason="needs a Kafka-compatible broker: set NEOCLOUD_SPEC_KAFKA_BROKERS (compose.kafka.yaml)")
def test_switching_to_kafka_does_not_move_queued_messages(neocloud_bin, scratch):
    """Switching to Kafka does not move queued messages: messages still waiting in Postgres are not delivered while Kafka
    is configured."""
    from neocloud.helpers import Node

    node = Node(neocloud_bin, scratch, "spec-kafka-switch").start()
    app = node.unique("queue-switch")
    path = f"/api/apps/{app}/queues/jobs/messages"
    delay = 10
    code = routed('return tostring(kv.get(req.path))', '''
local kv = require("neocloud:kv")
require("neocloud:queue").on_message("jobs", function(message)
    kv.put("/" .. message:body():get("task"), "delivered")
end)''')
    try:
        assert node.deploy(app, {"main.luau": code}, apis=HTTP + ["neocloud:kv", "neocloud:queue"],
                           queues={"jobs": {}}).status == 201
        assert node.post(path, {"body": {"task": "old"}, "delay": delay}).status == 202
        due = time.monotonic() + delay
        node.stop()

        node.extra_args = ["--kafka-brokers", KAFKA]
        node.start()
        assert node.get("/api/platform").data["adapters"]["queue"] == "kafka"
        assert node.post(path, {"body": {"task": "new"}}).status == 202
        assert until(lambda: node.app(app, "/new").text == "delivered", 30)
        time.sleep(max(0, due + 1 - time.monotonic()))
        assert node.app(app, "/old").text == "nil"
        node.stop()

        node.extra_args = []
        node.start()
        assert node.get("/api/platform").data["adapters"]["queue"] == "postgres"
        assert until(lambda: node.app(app, "/old").text == "delivered", 15)
    finally:
        node.dispose()

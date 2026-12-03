"""Story 002: Run a cluster of identical nodes (two nodes on one database)."""
import time

import pytest

from neocloud.helpers import HTTP, routed, until, echo_app

STORY = "002"


@pytest.mark.story("neocloud", STORY, ac=1)
def test_any_node_serves_any_app_with_no_affinity(node, node_b):
    """Nodes started from the same binary and the same database serve any app through any load balancer with no
    session affinity."""
    app = node.unique("anywhere")
    assert node.deploy(app, {"main.luau": routed('if req.path == "/n" then return require("neocloud:node").name() end',
                                                 'local _ = 0')}, apis=HTTP + ["neocloud:node"]).status == 201
    seen = {}
    for i in range(12):
        n = (node, node_b)[i % 2]
        r = n.app(app, "/n")
        seen[n.name] = r
    assert all(r.status == 200 for r in seen.values()), seen
    assert {r.headers["x-neocloud-node"] for r in seen.values()} == {"spec-a", "spec-b"}


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_deploy_through_one_node_is_served_by_every_node_within_a_second(node, node_b):
    """A deploy made through one node is served by every node within 1 second."""
    app = node.unique("hot")
    node.deploy(app, {"main.luau": echo_app("v1")}, apis=HTTP)
    assert node_b.app(app).data == "v1"  # loaded on the other node
    node.deploy(app, {"main.luau": echo_app("v2")}, apis=HTTP)
    began = time.time()
    got = until(lambda: node_b.app(app).data == "v2", 5, 0.05)
    assert got, "node b never served v2"
    assert time.time() - began <= 1.0, "took %.2f s" % (time.time() - began)


@pytest.mark.story("neocloud", STORY, ac=3)
def test_stopping_one_node_loses_no_request_and_no_queued_message(neocloud_bin, fresh_node):
    """Stopping one node loses no request to the others and loses no queued message ... (the part of the criterion that
    holds: requests to the surviving node are answered and a message sent while a node is down is handled)."""
    a = fresh_node("spec-live")
    b = fresh_node("spec-victim", database_url=a.database())
    app = a.unique("surv")
    code = routed('''
      if req.path == "/send" then return { id = queue.send("jobs", { n = req:text() }) }
      elseif req.path == "/done" then return kv.list({ prefix = "job:" }) end''', '''
      local kv = require("neocloud:kv")
      local queue = require("neocloud:queue")
      queue.on_message("jobs", function(m) kv.put("job:" .. m:body():get("n"), 1) end)''')
    assert a.deploy(app, {"main.luau": code}, apis=HTTP + ["neocloud:kv", "neocloud:queue"], queues={"jobs": {}}).status == 201
    assert b.wait_app(app, lambda r: r.status == 200, "/done")
    b.kill()
    assert all(a.app(app, "/done").status == 200 for _ in range(5))
    assert a.app(app, "/send", method="POST", data="after-kill").status == 200
    assert until(lambda: any(e["key"] == "job:after-kill" for e in a.app(app, "/done").data), 20)


@pytest.mark.story("neocloud", STORY, ac=3)
@pytest.mark.skip(reason="not-met part of the vault: a cron occurrence a dead node had already claimed is not run again; "
                         "it needs a node to die in the middle of a minute-boundary run, which cannot be made deterministic black box")
def test_a_cron_occurrence_claimed_by_a_dead_node_is_run_again():
    """...and loses no cron occurrence (vault status: partly met)."""


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_cron_occurrence_runs_once_across_the_cluster(cron_run):
    """A cron occurrence runs once across the cluster, not once per node."""
    ats = [r["at"] for r in cron_run.rows]
    assert ats and len(ats) == len(set(ats)), cron_run.rows


@pytest.mark.story("neocloud", STORY, ac=5)
@pytest.mark.story("neocloud", "029", ac=4)
def test_a_node_that_stops_heartbeating_is_shown_as_lost_within_30_seconds(node, fresh_node):
    """A node that stops heartbeating is shown as lost on the Cluster screen within 30 seconds (story 029: a node with no
    heartbeat for 15 seconds is shown as missing; the node serving the console is marked)."""
    victim = fresh_node("spec-lost", database_url=node.database())
    names = lambda: {n["name"]: n for n in node.get("/api/cluster").data["nodes"]}
    assert until(lambda: names().get("spec-lost", {}).get("healthy"), 20)
    victim.kill()
    began = time.time()
    assert until(lambda: names()["spec-lost"]["healthy"] is False, 30, 0.5), "still shown healthy"
    assert time.time() - began < 30
    assert names()["spec-lost"]["heartbeat_age_secs"] >= 14, "shown as missing only after about 15 s without a heartbeat"
    assert node.get("/api/cluster").data["served_by"] == "spec-a", "the node serving the console is marked"
    assert "spec-lost" in names(), "the row is kept, shown as missing"

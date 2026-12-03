"""Story 023: Run background work from a queue."""
import time

import pytest

from neocloud.helpers import HTTP, routed, until

STORY = "023"
APIS = HTTP + ["neocloud:kv", "neocloud:queue", "neocloud:sql"]

CODE = routed('''
  if req.path == "/attempts" then return kv.list({ prefix = "try:" }) end
  if req.path == "/handled" then return sql.query("SELECT body, extract(epoch FROM at)::float8 AS at FROM handled ORDER BY id") end''', '''
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local queue = require("neocloud:queue")
sql.exec("CREATE TABLE IF NOT EXISTS handled (id serial PRIMARY KEY, body text, at timestamptz DEFAULT now())")
queue.on_message("work", function(m)
  sql.exec("INSERT INTO handled (body) VALUES ($1)", { m:body():get("task") })
end)
queue.on_message("fails", function(m)
  kv.put("try:" .. m:body():get("task") .. ":" .. m.attempts, 1)
  error("cannot process " .. m:body():get("task"))
end)
queue.on_message("flaky", function(m)
  kv.put("try:" .. m:body():get("task") .. ":" .. m.attempts, 1)
  if m.attempts == 1 then error("first delivery fails") end
  sql.exec("INSERT INTO handled (body) VALUES ($1)", { m:body():get("task") })
end)''')


@pytest.fixture(scope="module")
def app(node):
    name = node.unique("queue")
    r = node.deploy(name, {"main.luau": CODE}, apis=APIS, queues={"work": {}, "fails": {"max_retries": 2}, "flaky": {}})
    assert r.status == 201, r
    node.app(name)
    return name


def send(node, app, queue, task, **kw):
    r = node.post("/api/apps/%s/queues/%s/messages" % (app, queue), dict({"body": {"task": task}}, **kw))
    assert r.status == 202, r
    return r.data["id"]


def handled(node, app):
    return {h["body"]: h["at"] for h in node.app(app, "/handled").data}


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_message_sent_with_a_delay_is_handled_no_earlier_than_the_delay(node, app):
    """A message sent with a delay is handled no earlier than the delay."""
    node.app(app, "/handled")
    began = time.time()
    send(node, app, "work", "later", delay=4)
    send(node, app, "work", "now")
    assert until(lambda: "now" in handled(node, app), 15)
    assert "later" not in handled(node, app), "the delayed message ran early"
    assert until(lambda: "later" in handled(node, app), 20)
    assert time.time() - began >= 3.8
    far = node.post("/api/apps/%s/queues/work/messages" % app, {"body": {"task": "far-future"}, "delay": 90000})
    assert far.status == 400 and "one day" in far.error, far  # a delay over a day is refused, not clamped


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_handler_that_raises_is_retried_up_to_max_retries_then_dead_lettered(node, app):
    """A handler that raises is retried up to `max_retries` and the message then goes to dead letters."""
    send(node, app, "fails", "doomed")
    def dead():
        q = node.get("/api/apps/%s/queues" % app).data
        return [d for d in q["dead_letters"] if d["body"] == {"task": "doomed"}]
    got = until(dead, 40, 0.5)
    assert got, "never dead-lettered"
    tries = sorted(e["key"] for e in node.get("/api/apps/%s/kv" % app, params={"prefix": "try:doomed"}).data["entries"])
    assert tries == ["try:doomed:1", "try:doomed:2", "try:doomed:3"], tries  # max_retries 2: delivered 3 times, counted from 1
    assert "cannot process doomed" in got[0]["reason"]


@pytest.mark.story("neocloud", STORY, ac=3)
def test_delivery_is_at_least_once(node, app):
    """Delivery is at least once (a message whose handler fails is delivered again until it is handled)."""
    send(node, app, "flaky", "twice")
    assert until(lambda: "twice" in handled(node, app), 30, 0.5)
    tries = {e["key"] for e in node.get("/api/apps/%s/kv" % app, params={"prefix": "try:twice"}).data["entries"]}
    assert {"try:twice:1", "try:twice:2"} <= tries


@pytest.mark.story("neocloud", STORY, ac=4)
def test_dead_letters_can_be_listed_and_redriven_from_the_api_and_mcp(node, app):
    """Dead letters can be listed and redriven from the console, API and MCP."""
    for q in ("nohandler-a", "nohandler-b"):
        send(node, app, q, q)
    assert until(lambda: len(node.get("/api/apps/%s/queues" % app).data["dead_letters"]) >= 2, 15)
    listed = node.mcp("queue_status", app=app)
    assert listed["dead_letters"] and node.get("/api/apps/%s/queues" % app).data["adapter"] == "postgres"
    n = node.post("/api/apps/%s/dead-letters/redrive" % app)
    assert n.status == 200 and n.data["redriven"] >= 2, n
    # redriven messages fail again at once (no consumer) and are dead letters once more, so MCP can redrive them too
    assert until(lambda: node.mcp("queue_status", app=app)["dead_letters"], 15)
    assert node.mcp("redrive_dead_letters", app=app)["redriven"] >= 1


@pytest.mark.story("neocloud", STORY, ac=5)
def test_a_message_for_a_queue_with_no_handler_goes_to_dead_letters_at_once(node, app):
    """A message for a queue the app has no handler for ... goes to dead letters at once."""
    send(node, app, "ghost-queue", "ghost")
    got = until(lambda: [d for d in node.get("/api/apps/%s/queues" % app).data["dead_letters"] if d["queue"] == "ghost-queue"], 10)
    assert got and got[0]["reason"] == "no consumer for this queue" and got[0]["attempts"] == 1


@pytest.mark.story("neocloud", STORY, ac=5)
def test_a_message_for_an_app_with_no_live_revision_goes_to_dead_letters_at_once(source_node, hosts):
    """...or for an app with no live revision, goes to dead letters at once (a catalog app still waiting for its first
    release to be accepted has no live revision)."""
    from neocloud.helpers import app_archive
    hosts.publish("v1.0.0", {"draft-1.0.0.tar.gz": app_archive("v1.0.0")})
    app = source_node.unique("draftq")
    r = source_node.put("/api/apps/%s/source" % app, {"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN,
                                                    "location": "acme/apps", "asset": "draft-*"})
    assert r.status == 200 and r.data["live"] is None
    sent = source_node.post("/api/apps/%s/queues/q/messages" % app, {"body": {"a": 1}})
    assert sent.status == 202, sent
    got = until(lambda: source_node.get("/api/apps/%s/queues" % app).data["dead_letters"], 10)
    assert got, "no dead letter for an app with no live revision"

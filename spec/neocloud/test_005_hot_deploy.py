"""Story 005: Deploy live on every node at once."""
import threading
import time

import pytest

from neocloud.helpers import HTTP, echo_app, routed, until

STORY = "005"

SLOW = routed('''
  if req.path == "/slow" then
    require("neocloud:sql").query("SELECT pg_sleep(1.5)")
    return "old"
  end
  if req.path == "/" then return "old" end''')


@pytest.mark.story("neocloud", STORY, ac=1)
def test_the_next_request_on_any_node_is_answered_by_the_new_revision_within_a_second(node, node_b):
    """After a deploy, the next request on any node is answered by the new revision within 1 second."""
    app = node.unique("swap")
    node.deploy(app, {"main.luau": echo_app("one")}, apis=HTTP)
    for n in (node, node_b):
        assert n.app(app).data == "one"
    node.deploy(app, {"main.luau": echo_app("two")}, apis=HTTP)
    began = time.time()
    for n in (node, node_b):
        assert until(lambda: n.app(app).data == "two", 3, 0.05), "%s still on the old revision" % n.name
    assert time.time() - began <= 1.0


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_request_running_when_the_deploy_lands_finishes_on_the_old_revision(node):
    """A request already running when the deploy lands finishes on the old revision."""
    app = node.unique("inflight")
    node.deploy(app, {"main.luau": SLOW}, apis=HTTP + ["neocloud:sql"])
    assert node.app(app).data == "old"
    out = {}
    t = threading.Thread(target=lambda: out.setdefault("r", node.app(app, "/slow")))
    t.start()
    time.sleep(0.4)
    node.deploy(app, {"main.luau": SLOW.replace('"old"', '"new"')}, apis=HTTP + ["neocloud:sql"])
    t.join(20)
    assert out["r"].status == 200 and out["r"].data == "old", out
    assert node.wait_app(app, lambda r: r.data == "new"), "the new revision never took over"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_deploy_that_fails_to_load_leaves_the_live_revision_serving(node):
    """A deploy that fails to load leaves the live revision serving."""
    app = node.unique("survivor")
    good = node.deploy(app, {"main.luau": echo_app("good")}, apis=HTTP)
    assert node.app(app).data == "good"
    bad = node.deploy(app, {"main.luau": 'require("neocloud:http")\nerror("boom at load")'}, apis=HTTP)
    assert bad.status == 201
    want = "%s failed to load: still serving %s" % (bad.data["revision"][:8], good.data["revision"][:8])
    assert node.wait_log(app, want.replace("(", "\\(")), "the log does not say the old revision still serves"
    answers = [node.app(app) for _ in range(5)]
    assert all(a.status == 200 and a.data == "good" for a in answers), answers


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_first_revision_that_fails_to_load_answers_502_and_says_why_until_a_good_one_is_deployed(node, node_b):
    """...a node that has never loaded the app has nothing to keep serving: a first revision that fails to load answers
    502 on every node and says why in the app's log, and the next good deploy serves at once."""
    app = node.unique("neverloaded")
    bad = node.deploy(app, {"main.luau": 'require("neocloud:http")\nerror("boom at first load")'}, apis=HTTP)
    assert bad.status == 201
    for n in (node, node_b):
        r = n.app(app)
        assert r.status == 502, (n.name, r)
    assert node.wait_log(app, r"%s failed to load: .*boom at first load" % bad.data["revision"][:8])
    assert node.deploy(app, {"main.luau": echo_app("fixed")}, apis=HTTP).status == 201
    for n in (node, node_b):
        assert until(lambda: n.app(app).data == "fixed", 5, 0.1), n.name


@pytest.mark.story("neocloud", STORY, ac=4)
def test_a_node_that_never_served_the_app_loads_it_on_first_request_and_unloads_it_when_idle(limits_node):
    """A node that has never served the app loads it on its first request and unloads it after 120 seconds idle
    (configurable: here --idle-evict-secs 4)."""
    n = limits_node
    app = n.unique("lazy")
    n.deploy(app, {"main.luau": echo_app("lazy")}, apis=HTTP)
    loaded = lambda: app in n.get("/api/cluster").data["nodes"][0]["loaded"]
    assert n.get("/api/platform").data["limits"]["idle_evict_secs"] == 4
    assert not loaded(), "loaded before any request"
    assert n.app(app).data == "lazy"
    assert until(loaded, 12, 0.5), "not loaded by its first request (the cluster view follows the 5 s heartbeat)"
    assert until(lambda: not loaded(), 60, 1.0), "never unloaded after going idle"
    assert n.app(app).data == "lazy", "an unloaded app must load again on the next request"

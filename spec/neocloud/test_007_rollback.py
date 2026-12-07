"""Story 007: Roll back to an earlier revision."""
import time

import pytest

from neocloud.helpers import HTTP, echo_app, same, until

STORY = "007"
KV_APP = 'require("neocloud:http")\nrequire("neocloud:kv")\nrequire("neocloud:http").on_request(function() return "%s" end)\n'
# requires `@neoc/time` with its scope in another case, and declares only `neocloud:http`
TIME_APP = 'local time = require("@Neoc/time")\nrequire("neocloud:http").on_request(function() return "%s" end)\n'


def two(node, label_a="a", label_b="b"):
    app = node.unique("undo")
    a = node.deploy(app, {"main.luau": echo_app(label_a)}, apis=HTTP, label=label_a).data["revision"]
    b = node.deploy(app, {"main.luau": echo_app(label_b)}, apis=HTTP, label=label_b).data["revision"]
    return app, a, b


@pytest.mark.story("neocloud", STORY, ac=1)
def test_cli_rollback_makes_the_revision_live_on_every_node_within_a_second(node, node_b):
    """`neocloud rollback <app> <revision>` makes that revision live on every node within 1 second."""
    app, a, b = two(node)
    for n in (node, node_b):
        assert n.wait_app(app, lambda r: r.data == "b")
    r = node.cli("rollback", app, a)
    assert r.returncode == 0, r.stderr
    began = time.time()
    for n in (node, node_b):
        assert until(lambda: n.app(app).data == "a", 3, 0.05), n.name
    assert time.time() - began <= 1.0
    assert node.get("/api/apps").data["apps"][app] == a


@pytest.mark.story("neocloud", STORY, ac=1)
def test_an_unknown_revision_is_not_found(node):
    """...the full revision id is needed; an unknown one answers `no such revision`."""
    app, a, b = two(node)
    r = node.post("/api/apps/%s/rollback" % app, {"revision": "nope"})
    assert r.status == 404 and "no such revision" in r.error
    assert node.cli("rollback", app, "nope").returncode != 0


@pytest.mark.story("neocloud", STORY, ac=2)
def test_rolling_back_makes_no_new_revision_and_fetches_nothing(node):
    """Rolling back does not download or rebuild anything: no new revision is made."""
    app, a, b = two(node)
    before = [r["id"] for r in node.get("/api/apps/%s/deployments" % app).data["revisions"]]
    assert node.post("/api/apps/%s/rollback" % app, {"revision": a}).status == 200
    after = node.get("/api/apps/%s/deployments" % app).data["revisions"]
    assert [r["id"] for r in after] == before
    assert [r["id"] for r in after if r["active"]] == [a]


def held_setup(node):
    app = node.unique("held")
    a = node.deploy(app, {"main.luau": KV_APP % "A"}, apis=HTTP + ["neocloud:kv"]).data["revision"]
    b = node.deploy(app, {"main.luau": echo_app("B")}, apis=HTTP).data["revision"]
    assert node.delete("/api/apps/%s/grants/neocloud:kv" % app).status == 200
    return app, a, b


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_rollback_needing_a_revoked_module_is_held_until_accepted(node):
    """A rollback to a revision that needs a module the app is no longer granted is held for approval like a release:
    the live version keeps running until a person accepts it."""
    app, a, b = held_setup(node)
    r = node.post("/api/apps/%s/rollback" % app, {"revision": a})
    assert r.status == 200 and r.data["held"] is True and same(r.data["extra"], ["neocloud:kv"]), r
    assert node.app(app).data == "B"
    held = {x["id"]: x for x in node.get("/api/apps/%s/deployments" % app).data["revisions"]}
    assert same(held[a]["held"], ["neocloud:kv"]) and held[b]["active"] is True
    assert node.wait_log(app, "rollback to .* waits for approval", level="warn")
    ok = node.post("/api/apps/%s/rollback" % app, {"revision": a, "accept": True})
    assert ok.status == 200 and ok.data["held"] is False
    assert node.wait_app(app, lambda r: r.data == "A")
    assert "neocloud:kv" in node.grants(app)["granted"]


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_module_required_in_another_case_is_needed_by_the_revision_it_is_in(node):
    """...a revision needs what its code requires, named as it loads: `require("@Neoc/time")` needs `@neoc/time`, even
    when the revision does not declare it, so a rollback to it after `@neoc/time` is revoked is held too."""
    app = node.unique("cased")
    node.deploy(app, {"main.luau": echo_app("B")}, apis=HTTP)
    assert node.post("/api/apps/%s/grants/%%40neoc%%2Ftime" % app).status == 200
    a = node.deploy(app, {"main.luau": TIME_APP % "A"}, apis=HTTP).data["revision"]
    assert node.wait_app(app, lambda r: r.data == "A"), "a granted module loads whatever the case of its scope"
    node.deploy(app, {"main.luau": echo_app("C")}, apis=HTTP)
    assert node.wait_app(app, lambda r: r.data == "C")
    assert node.delete("/api/apps/%s/grants/%%40neoc%%2Ftime" % app).status == 200
    r = node.post("/api/apps/%s/rollback" % app, {"revision": a})
    assert r.status == 200 and r.data["held"] is True and same(r.data["extra"], ["@neoc/time"]), r
    assert node.app(app).data == "C"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_the_cli_accepts_a_held_rollback_with_a_flag(node):
    """...accepting (`neocloud rollback --accept`) grants those modules and rolls back."""
    app, a, b = held_setup(node)
    first = node.cli("rollback", app, a)
    assert node.app(app).data == "B", first
    accepted = node.cli("rollback", app, a, "--accept")
    assert accepted.returncode == 0, accepted.stderr
    assert node.wait_app(app, lambda r: r.data == "A")


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_held_rollback_is_dropped_by_a_later_deploy_or_rollback(node):
    """...any later deploy or rollback drops the held one."""
    app, a, b = held_setup(node)
    node.post("/api/apps/%s/rollback" % app, {"revision": a})
    node.deploy(app, {"main.luau": echo_app("C")}, apis=HTTP)
    revs = node.get("/api/apps/%s/deployments" % app).data["revisions"]
    assert all(r["held"] is None for r in revs), revs


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_log_records_who_rolled_back_and_to_which_revision(node):
    """The log records who or what rolled back and to which revision (`console`, `cli` or `mcp`)."""
    app, a, b = two(node)
    node.cli("rollback", app, a)
    assert node.wait_log(app, r"rolled back to %s.*cli|cli.*%s" % (a[:8], a[:8])), node.log_text(app)
    node.mcp("rollback_app", app=app, revision=b)
    assert node.wait_log(app, r"mcp.*%s|%s.*mcp" % (b[:8], b[:8])), node.log_text(app)
    node.post("/api/apps/%s/rollback" % app, {"revision": a})
    assert node.wait_log(app, r"console.*%s|%s.*console" % (a[:8], a[:8])), node.log_text(app)

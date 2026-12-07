"""Stories 018 and 019: holding a release that asks for more modules, and changing an app's source."""
import pytest

from neocloud.helpers import HTTP_ONLY, app_archive, echo_text, release_of, same, view

GH = lambda hosts, **kw: dict({"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps"}, **kw)
GL = lambda hosts, **kw: dict({"kind": "gitlab", "url": hosts.gl_origin, "token": hosts.GL_TOKEN, "location": "team/apps"}, **kw)


def pub(hosts, tag, apis=None, **kw):
    hosts.publish(tag, {"app-%s.tar.gz" % tag.lstrip("v"): app_archive(tag, apis=apis, **kw)})


def sync(node, app):
    assert node.post("/api/apps/%s/source/sync" % app).status == 200
    return view(node, app)


@pytest.fixture
def live(source_node, hosts):
    """An auto-deploy app on this test's own host with v1.0.0 live and granted exactly neocloud:http."""
    pub(hosts, "v1.0.0")
    app = source_node.unique("held")
    r = source_node.put("/api/apps/%s/source" % app, GH(hosts, asset="app-*.tar.gz"))
    assert r.status == 200 and release_of(r.data, "v1.0.0")["needs_approval"]
    assert source_node.post("/api/apps/%s/source/releases/v1.0.0/accept" % app).status == 201
    return source_node, hosts, app


@pytest.mark.story("neocloud", "018", ac=1)
def test_a_release_declaring_the_granted_modules_or_fewer_deploys_as_usual(live):
    """A release declaring the granted modules or fewer deploys as usual."""
    n, h, app = live
    n.post("/api/apps/%s/grants/%%40neoc%%2Fjson" % app)
    pub(h, "v1.1.0", apis=HTTP_ONLY + ["@neoc/json"])
    assert sync(n, app)["live"] == "v1.1.0"
    pub(h, "v1.2.0", apis=HTTP_ONLY)
    assert sync(n, app)["live"] == "v1.2.0"
    assert same(n.grants(app)["granted"], HTTP_ONLY + ["@neoc/json"]), "grants stay as they were when a release declares fewer"


@pytest.mark.story("neocloud", "018", ac=2)
def test_a_release_declaring_more_is_held_with_the_extra_modules_even_with_auto_deploy(live):
    """A release declaring more is shown as needing approval, with the extra modules listed, and is not deployed, even
    with auto-deploy on."""
    n, h, app = live
    pub(h, "v1.1.0", apis=HTTP_ONLY + ["@neoc/regex"])
    v = sync(n, app)
    r = release_of(v, "v1.1.0")
    assert r["status"] == "needs-approval" and r["needs_approval"] is True and r["extra"] == ["@neoc/regex"], r
    assert v["live"] == "v1.0.0"
    proj = [p for p in n.get("/api/projects").data["projects"] if p["name"] == app][0]
    assert proj["source"]["needs_approval"] == "v1.1.0" and proj["source"]["extra"] == ["@neoc/regex"]
    by_hand = n.post("/api/apps/%s/source/releases/v1.1.0/deploy" % app)
    assert by_hand.status == 202 and by_hand.data["needs_approval"] is True and by_hand.data["extra"] == ["@neoc/regex"]
    via_mcp = n.mcp("deploy_release", app=app, tag="v1.1.0")
    assert via_mcp["needs_approval"] is True and via_mcp["live"] is False


@pytest.mark.story("neocloud", "018", ac=3)
def test_the_live_version_keeps_running_while_a_release_is_held(live):
    """The live version keeps running while a release is held."""
    n, h, app = live
    pub(h, "v1.1.0", apis=HTTP_ONLY + ["@neoc/regex"])
    sync(n, app)
    assert n.app(app).text == "v1.0.0" and n.app(app).headers["x-neocloud-revision"] == n.get("/api/apps").data["apps"][app]


@pytest.mark.story("neocloud", "018", ac=4)
def test_accepting_makes_the_grants_exactly_what_the_release_declares(live):
    """Accepting makes the app's grants exactly the modules that release declares and deploys it; nothing in a release
    grants itself."""
    n, h, app = live
    n.post("/api/apps/%s/grants/%%40neoc%%2Ftime" % app)
    pub(h, "v1.1.0", apis=HTTP_ONLY + ["@neoc/regex"])
    sync(n, app)
    assert "@neoc/regex" not in n.grants(app)["granted"], "nothing grants itself"
    assert n.post("/api/apps/%s/source/releases/v1.1.0/accept" % app).status == 201
    assert view(n, app)["live"] == "v1.1.0"
    assert same(n.grants(app)["granted"], HTTP_ONLY + ["@neoc/regex"]), "@neoc/time, no longer declared, is revoked"


@pytest.mark.story("neocloud", "018", ac=5)
def test_approval_can_be_given_from_the_api_or_mcp(live):
    """Approval can be given from the Releases page (the API behind it), the API or MCP."""
    n, h, app = live
    pub(h, "v1.1.0", apis=HTTP_ONLY + ["@neoc/regex"])
    sync(n, app)
    out = n.mcp("accept_release", app=app, tag="v1.1.0")
    assert out["live"] is True and out["revision"]
    assert view(n, app)["live"] == "v1.1.0"
    assert any(e["by"] == "mcp" and e["module"] == "@neoc/regex" for e in n.history(app))
    pub(h, "v1.2.0", apis=HTTP_ONLY + ["@neoc/regex", "@neoc/csv"])
    sync(n, app)
    assert n.post("/api/apps/%s/source/releases/v1.2.0/accept" % app).status == 201
    assert any(e["by"] == "install" and e["module"] == "@neoc/csv" for e in n.history(app))


@pytest.mark.story("neocloud", "018", ac=6)
def test_only_the_newest_held_release_waits_and_an_older_one_can_still_be_deployed_by_hand(live):
    """Only the newest held release waits: an older held release is superseded, though a person can still deploy it by
    hand."""
    n, h, app = live
    pub(h, "v2.0.0", apis=HTTP_ONLY + ["@neoc/hex"])
    sync(n, app)
    pub(h, "v2.1.0", apis=HTTP_ONLY + ["@neoc/hex", "@neoc/diff"])
    v = sync(n, app)
    assert release_of(v, "v2.1.0")["status"] == "needs-approval"
    older = release_of(v, "v2.0.0")
    assert older["status"] == "superseded" and older["needs_approval"] is False, older
    again = n.post("/api/apps/%s/source/releases/v2.0.0/deploy" % app)
    assert again.status == 202 and again.data["needs_approval"] is True
    v = view(n, app)
    assert release_of(v, "v2.0.0")["status"] == "superseded" and release_of(v, "v2.1.0")["status"] == "needs-approval"
    assert n.post("/api/apps/%s/source/releases/v2.0.0/accept" % app).status == 201
    assert view(n, app)["live"] == "v2.0.0"


@pytest.mark.story("neocloud", "018", ac=7)
def test_after_a_revoke_the_live_release_is_held_again_from_the_catalog_but_not_directly(live):
    """After a revoke, deploying the live release again from the catalog holds it again; a direct deploy is not held and
    leaves the module pending."""
    n, h, app = live
    n.delete("/api/apps/%s/grants/neocloud:http" % app)
    again = n.post("/api/apps/%s/source/releases/v1.0.0/deploy" % app)
    assert again.status == 202 and again.data["needs_approval"] is True and again.data["extra"] == HTTP_ONLY, again
    direct = n.deploy(app, {"main.luau": echo_text("direct")}, apis=HTTP_ONLY, grant=False)
    assert direct.status == 201 and direct.data["pending"] == HTTP_ONLY and direct.data["granted"] == []


# -- story 019 ----------------------------------------------------------------------------------------------------------

@pytest.mark.story("neocloud", "019", ac=1)
def test_saving_without_a_token_keeps_the_stored_one_and_a_new_host_requires_it_again(live):
    """Saving without a token keeps the stored one; changing the host requires the token again."""
    n, h, app = live
    kept = n.put("/api/apps/%s/source" % app, {"location": "acme/apps", "asset": "app-*.tar.gz", "auto_deploy": False})
    assert kept.status == 200 and kept.data["token"] is True and kept.data["auto_deploy"] is False and kept.data["sync_error"] is None, kept.data
    moved = n.put("/api/apps/%s/source" % app, {"kind": "gitlab", "url": h.gl_origin, "location": "team/apps", "asset": "app-*.tar.gz"})
    assert moved.status == 400 and "token" in moved.error.lower(), moved
    assert view(n, app)["kind"] == "github"
    again = n.put("/api/apps/%s/source" % app, GL(h, asset="app-*.tar.gz"))
    assert again.status == 200 and again.data["kind"] == "gitlab"


@pytest.mark.story("neocloud", "019", ac=2)
def test_a_token_never_follows_an_app_to_another_host(live):
    """A token never follows an app to another host."""
    n, h, app = live
    moved = n.put("/api/apps/%s/source" % app, {"kind": "github", "url": h.origin(h.gitlab), "location": "acme/apps", "asset": "app-*.tar.gz"})
    assert moved.status == 400, moved
    assert h.GH_TOKEN not in str(h.requests_seen)


@pytest.mark.story("neocloud", "019", ac=3)
def test_a_change_is_checked_as_on_add_and_the_live_revision_is_untouched(live):
    """The change is checked as on add and the live revision is untouched."""
    n, h, app = live
    before = n.get("/api/apps").data["apps"][app]
    bad = n.put("/api/apps/%s/source" % app, {"location": "acme/secret", "asset": "app-*.tar.gz"})
    assert bad.status == 400
    assert view(n, app)["location"].endswith("acme/apps"), "a refused change stores nothing"
    ok = n.put("/api/apps/%s/source" % app, {"location": "acme/apps", "asset": "app-*.tar.gz", "auto_deploy": False})
    assert ok.status == 200
    assert n.get("/api/apps").data["apps"][app] == before and n.app(app).text == "v1.0.0"


@pytest.mark.story("neocloud", "019", ac=4)
def test_remove_token_deletes_it_and_removing_the_app_from_the_catalog_keeps_it_running(live):
    """Remove token deletes the stored token; removing the app from the catalog stops following releases and keeps the
    app running."""
    n, h, app = live
    h.public = True  # a public repository needs no token, so the stored one can go
    removed = n.put("/api/apps/%s/source" % app, {"location": "acme/apps", "asset": "app-*.tar.gz", "token": ""})
    assert removed.data["token"] is False, removed.data
    hook = view(n, app)["webhook"]["path"]
    assert n.delete("/api/apps/%s/source" % app).status == 204
    assert n.get("/api/apps/%s/source" % app).status == 404
    assert n.app(app).text == "v1.0.0", "the app keeps running"
    assert n.post(hook, data="x", token=None).status == 404, "its webhook is gone"
    before = h.listings
    pub(h, "v1.5.0")
    import time
    time.sleep(12)
    assert h.listings == before, "an app removed from the catalog is no longer polled"

"""Stories 016 and 017: keeping an app in step with its releases, and auto-deploy against picking the version."""
import time

import pytest

from neocloud.helpers import app_archive, release_of, until, view

GH = lambda hosts, **kw: dict({"kind": "github", "url": hosts.gh_origin, "token": hosts.GH_TOKEN, "location": "acme/apps"}, **kw)
GL = lambda hosts, **kw: dict({"kind": "gitlab", "url": hosts.gl_origin, "token": hosts.GL_TOKEN, "location": "team/apps"}, **kw)


def add(node, hosts, app, pattern, auto=True, first="v1.0.0", **kw):
    """Add an app from releases, accept its held first release, and return its view."""
    r = node.put("/api/apps/%s/source" % app, GH(hosts, asset=pattern, auto_deploy=auto, **kw))
    assert r.status == 200, r
    if r.data["live"] is None:
        if not auto:
            node.post("/api/apps/%s/source/releases/%s/deploy" % (app, first))
        assert node.post("/api/apps/%s/source/releases/%s/accept" % (app, first)).status == 201
    return view(node, app)


def sync(node, app):
    r = node.post("/api/apps/%s/source/sync" % app)
    assert r.status == 200, r
    return view(node, app)


def pub(hosts, prefix, tag, **kw):
    version = tag.lstrip("v")
    prerelease = kw.pop("prerelease", False)
    hosts.publish(tag, {"%s-%s.tar.gz" % (prefix, version): app_archive(tag, **kw)}, prerelease=prerelease)


@pytest.fixture
def lane(hosts):
    """The asset prefix, with a v1.0.0 published on this test's own fake host."""
    pub(hosts, "app", "v1.0.0")
    return "app"


# -- 016 -------------------------------------------------------------------------------------------------------------

@pytest.mark.story("neocloud", "016", ac=1)
def test_the_webhook_is_a_secret_url_that_only_starts_a_fetch(source_node, hosts, lane):
    """Each app has a webhook URL containing a secret; a request to it starts a fetch and nothing in the request is read
    or trusted."""
    import re
    app = source_node.unique("hook")
    v = add(source_node, hosts, app, lane + "-*.tar.gz")
    path = v["webhook"]["path"]
    assert re.fullmatch(r"/api/webhooks/%s/[0-9a-f]{64}" % app, path), path
    pub(hosts, lane, "v1.1.0")
    # a delivery with garbage claiming a different release changes nothing but starting a fetch
    r = source_node.post(path, data="not json at all", headers={"x-github-event": "ping"}, token=None)
    assert r.status == 202 and r.data == {"fetching": app}, r
    assert until(lambda: view(source_node, app)["live"] == "v1.1.0", 20), "the fetch did not find v1.1.0"
    assert source_node.post("/api/webhooks/%s/%s" % (app, "0" * 64), json_body={}, token=None).status == 404
    assert source_node.post("/api/webhooks/no-such-app-here/%s" % ("0" * 64), json_body={}, token=None).status == 404


@pytest.mark.story("neocloud", "016", ac=1)
def test_the_webhook_needs_no_bearer_token_even_when_the_api_has_one(auth_node, hosts, lane):
    """...a request to it starts a fetch (the webhook uses its own secret, not the API token)."""
    app = auth_node.unique("hookauth")
    r = auth_node.put("/api/apps/%s/source" % app, GH(hosts, asset=lane + "-*.tar.gz"))
    assert r.status == 200, r
    path = r.data["webhook"]["path"]
    assert auth_node.post(path, data="x", token=None).status == 202
    assert auth_node.get("/api/apps/%s/source" % app, token=None).status == 401


@pytest.mark.story("neocloud", "016", ac=2)
def test_a_burst_of_deliveries_causes_at_most_one_fetch_at_once_and_one_after(source_node, hosts, lane):
    """A burst of deliveries causes at most one fetch at once and one after the burst."""
    import concurrent.futures
    app = source_node.unique("burst")
    v = add(source_node, hosts, app, lane + "-*.tar.gz")
    path = v["webhook"]["path"]
    time.sleep(6)
    before = hosts.listings
    with concurrent.futures.ThreadPoolExecutor(6) as ex:
        rs = list(ex.map(lambda _: source_node.post(path, data="x", token=None), range(6)))
    time.sleep(8)
    fetched = hosts.listings - before
    assert all(r.status == 202 for r in rs)
    assert 1 <= fetched <= 2, "a burst of 6 caused %d fetches" % fetched


@pytest.mark.story("neocloud", "016", ac=3)
def test_sync_now_fetches_immediately(source_node, hosts, lane):
    """Sync now fetches immediately."""
    app = source_node.unique("sync")
    add(source_node, hosts, app, lane + "-*.tar.gz", auto=False)
    pub(hosts, lane, "v1.2.0")
    v = sync(source_node, app)
    assert release_of(v, "v1.2.0") is not None and v["latest"] == "v1.2.0", v
    assert source_node.mcp("sync_releases", app=app)["app"] == app


@pytest.mark.story("neocloud", "016", ac=4)
def test_polling_finds_a_release_with_no_webhook_and_an_unchanged_repository_costs_nothing(source_node, hosts, lane):
    """Every node polls each app every 60 seconds (configurable: this node polls every 10) and an app is synced by one
    node at a time; an unchanged repository costs no rate limit (answered 304 to the stored ETag)."""
    app = source_node.unique("poll")
    add(source_node, hosts, app, lane + "-*.tar.gz")
    pub(hosts, lane, "v1.3.0")
    assert until(lambda: view(source_node, app)["live"] == "v1.3.0", 40, 0.5), "polling never found v1.3.0"
    before = hosts.unchanged
    assert until(lambda: hosts.unchanged > before, 30, 0.5), "an unchanged repository was not answered 304"


@pytest.mark.story("neocloud", "016", ac=5)
def test_a_release_is_built_once_even_with_several_nodes(neocloud_bin, source_node, hosts, lane, fresh_node):
    """A release is built once even with several nodes."""
    other = fresh_node("spec-source-b", database_url=source_node.database(), args=["--source-poll-secs", "10"])
    app = source_node.unique("once")
    add(source_node, hosts, app, lane + "-*.tar.gz", auto=True)
    before = hosts.downloads
    pub(hosts, lane, "v1.4.0")
    assert until(lambda: view(source_node, app)["live"] == "v1.4.0", 40, 0.5)
    time.sleep(12)  # both nodes have polled by now
    assert hosts.downloads - before == 1, "the archive was downloaded %d times" % (hosts.downloads - before)


# -- 017 -------------------------------------------------------------------------------------------------------------

@pytest.mark.story("neocloud", "017", ac=1)
def test_with_auto_deploy_the_newest_release_goes_live_and_newer_prereleases_become_previews(source_node, hosts, lane):
    """With auto-deploy on, the newest release goes live once synced and newer prereleases become previews."""
    app = source_node.unique("auto")
    add(source_node, hosts, app, lane + "-*.tar.gz")
    pub(hosts, lane, "v1.1.0")
    pub(hosts, lane, "v1.2.0-rc.1", prerelease=True)
    v = sync(source_node, app)
    assert v["live"] == "v1.1.0"
    rc = release_of(v, "v1.2.0-rc.1")
    assert rc["status"] == "preview" and rc["revision"], rc
    assert source_node.app("%s@%s" % (app, rc["revision"])).text == "v1.2.0-rc.1"
    assert source_node.app(app).text == "v1.1.0"


@pytest.mark.story("neocloud", "017", ac=2)
def test_with_auto_deploy_off_nothing_goes_live_and_the_update_is_shown(source_node, hosts, lane):
    """With it off, nothing goes live by itself and the project card and Releases page show that a newer version exists."""
    app = source_node.unique("manual")
    v = add(source_node, hosts, app, lane + "-*.tar.gz", auto=False)
    assert v["live"] == "v1.0.0" or v["live"] is None
    pub(hosts, lane, "v1.5.0")
    v = sync(source_node, app)
    assert v["live"] != "v1.5.0" and v["latest"] == "v1.5.0" and v["update_available"] is True
    project = [p for p in source_node.get("/api/projects").data["projects"] if p["name"] == app][0]
    assert project["source"]["latest"] == "v1.5.0"


@pytest.mark.story("neocloud", "017", ac=3)
def test_a_release_built_before_goes_live_again_without_a_download(source_node, hosts, lane):
    """A release built before goes live again without a download."""
    app = source_node.unique("reuse")
    add(source_node, hosts, app, lane + "-*.tar.gz")
    pub(hosts, lane, "v1.6.0-rc.1", prerelease=True)
    source_node.post("/api/apps/%s/source/sync" % app)
    assert release_of(view(source_node, app), "v1.6.0-rc.1")["status"] == "preview"
    before = hosts.downloads
    r = source_node.post("/api/apps/%s/source/releases/v1.6.0-rc.1/deploy" % app)
    assert r.status == 201 and r.data.get("reused") is True and hosts.downloads == before, r.data
    assert view(source_node, app)["live"] == "v1.6.0-rc.1"


@pytest.mark.story("neocloud", "017", ac=4)
def test_a_failed_release_leaves_the_live_one_running_and_shows_its_reason(source_node, hosts, lane):
    """A failed release leaves the live one running and shows its reason."""
    app = source_node.unique("fail")
    add(source_node, hosts, app, lane + "-*.tar.gz")
    pub(hosts, lane, "v1.7.0", broken=True)
    v = sync(source_node, app)
    r = release_of(v, "v1.7.0")
    assert r["status"] == "failed" and "no main.luau" in r["error"], r
    assert v["live"] == "v1.0.0" and source_node.app(app).text == "v1.0.0"
    assert source_node.wait_log(app, r"release v1\.7\.0 could not be deployed", level="warn")


@pytest.mark.story("neocloud", "017", ac=5)
def test_a_semver_prerelease_tag_or_a_gitlab_upcoming_release_counts_as_a_prerelease(source_node, hosts, lane):
    """A GitLab upcoming release or a semver prerelease tag counts as a prerelease."""
    app = source_node.unique("gl")
    r = source_node.put("/api/apps/%s/source" % app, GL(hosts, asset=lane + "-*.tar.gz"))
    assert r.status == 200, r
    pub(hosts, lane, "v2.0.0-rc.1")  # not marked a prerelease by the host: GitLab only has `upcoming_release`
    hosts.publish("v2.1.0", {"%s-2.1.0.tar.gz" % lane: app_archive("v2.1.0")}, upcoming=True)
    v = sync(source_node, app)
    assert release_of(v, "v2.0.0-rc.1")["prerelease"] is True, release_of(v, "v2.0.0-rc.1")
    assert release_of(v, "v2.1.0")["prerelease"] is True, release_of(v, "v2.1.0")
    assert release_of(v, "v1.0.0")["prerelease"] is False


@pytest.mark.story("neocloud", "017", ac=6)
def test_with_auto_deploy_off_every_release_offers_deploy_and_preview(source_node, hosts, lane):
    """With auto-deploy off, every release offers Deploy and Preview so a person picks the version."""
    app = source_node.unique("pick")
    add(source_node, hosts, app, lane + "-*.tar.gz", auto=False)
    pub(hosts, lane, "v1.8.0")
    source_node.post("/api/apps/%s/source/sync" % app)
    p = source_node.post("/api/apps/%s/source/releases/v1.8.0/preview" % app)
    assert p.status == 201, p
    rev = release_of(view(source_node, app), "v1.8.0")["revision"]
    assert source_node.app("%s@%s" % (app, rev)).text == "v1.8.0" and source_node.app(app).text == "v1.0.0"
    d = source_node.post("/api/apps/%s/source/releases/v1.8.0/deploy" % app)
    assert d.status in (201, 202), d

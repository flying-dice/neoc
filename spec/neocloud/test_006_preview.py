"""Story 006: Preview a revision before it is live."""
import pytest

from neocloud.helpers import HTTP, echo_app

STORY = "006"


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_revision_serves_at_its_own_url_while_the_live_one_keeps_the_app_url(node):
    """`/apps/<app>@<revision>/` serves that revision while the live revision keeps serving `/apps/<app>/` (and the
    `<revision>.<app>.<domain>` host form)."""
    app = node.unique("prev")
    old = node.deploy(app, {"main.luau": echo_app("old")}, apis=HTTP).data["revision"]
    new = node.deploy(app, {"main.luau": echo_app("new")}, apis=HTTP).data["revision"]
    node.post("/api/apps/%s/rollback" % app, {"revision": old})
    assert node.wait_app(app, lambda r: r.data == "old")
    assert node.app("%s@%s" % (app, new)).data == "new"
    by_host = node.request("GET", "/", token=None, headers={"host": "%s.%s.localhost" % (new, app)})
    assert by_host.data == "new"
    assert node.app(app).data == "old"
    assert node.app("%s@%s" % (app, new)).headers["x-neocloud-revision"] == new


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_preview_of_a_revision_that_does_not_exist_is_a_clear_not_found(node):
    """A preview of a revision that does not exist answers a clear not-found."""
    app = node.unique("prev")
    node.deploy(app, {"main.luau": echo_app()}, apis=HTTP)
    r = node.app("%s@%s" % (app, "0123456789abcdef"))
    assert r.status == 404 and "no such deployment" in r.error, r
    r = node.app("%s@%s" % (app, "not-hex"))
    assert r.status == 404, r

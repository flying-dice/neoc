"""Story 007 (and 006 AC1) as the Deployments page shows them: make a revision live again, and a rollback that is held."""
import pytest
import requests
from playwright.sync_api import expect

from neocloud.helpers import HTTP, echo_app
from neocloud.ui.conftest import slug
from neocloud.ui.helpers import deploy

KV_APP = 'require("neocloud:http")\nrequire("neocloud:kv")\nrequire("neocloud:http").on_request(function() return "A" end)\n'


@pytest.mark.story("neocloud", "007", ac=1)
def test_make_live_switches_the_revision_that_visitors_get(ui, node):
    """`neocloud rollback <app> <revision>` makes that revision live on every node ... (the console's Make live button is
    the same call)."""
    app = node.unique("undo")
    a = deploy(node, app, {"main.luau": echo_app("a")}, label="a")
    b = deploy(node, app, {"main.luau": echo_app("b")}, label="b")
    assert node.wait_app(app, lambda r: r.data == "b")
    ui.open_app(app, "deployments")
    ui.t("revision-row-%s-rollback" % slug(a)).click()
    expect(ui.t("revision-row-%s" % slug(a))).to_have_attribute("data-live", "true")
    expect(ui.t("revision-row-%s-live" % slug(a))).to_be_visible()
    expect(ui.t("revision-row-%s" % slug(b))).to_have_attribute("data-live", "false")
    assert node.wait_app(app, lambda r: r.data == "a", timeout=5)


@pytest.mark.story("neocloud", "006", ac=1)
def test_preview_serves_that_revision_while_the_live_one_keeps_serving(ui, node):
    """`/apps/<app>@<revision>/` serves that revision while the live revision keeps serving `/apps/<app>/` (the Preview
    button of each revision links there)."""
    app = node.unique("peek")
    a = deploy(node, app, {"main.luau": echo_app("old")})
    deploy(node, app, {"main.luau": echo_app("new")})
    ui.open_app(app, "deployments")
    href = ui.t("revision-row-%s-preview" % slug(a)).get_attribute("href")
    assert href.endswith("/apps/%s@%s/" % (app, a)), href
    assert requests.get(node.url + href, timeout=10).text == "old"
    assert node.app(app).data == "new"


@pytest.mark.story("neocloud", "007", ac=3)
def test_a_rollback_needing_a_revoked_module_is_held_and_accepted_from_the_page(ui, node):
    """A rollback to a revision that needs a module the app is no longer granted is held for approval like a release: the
    live version keeps running until a person accepts it (the Deployments page lists it as held with Accept and roll back)."""
    app = node.unique("held")
    a = deploy(node, app, {"main.luau": KV_APP}, apis=HTTP + ["neocloud:kv"])
    b = deploy(node, app, {"main.luau": echo_app("B")}, apis=HTTP)
    assert node.delete("/api/apps/%s/grants/neocloud:kv" % app).status == 200
    ui.open_app(app, "deployments")
    ui.t("revision-row-%s-rollback" % slug(a)).click()
    row = ui.t("revision-row-%s" % slug(a))
    expect(row).to_have_attribute("data-held", "true")
    expect(ui.t("revision-row-%s-held" % slug(a))).to_be_visible()
    expect(ui.t("revision-row-%s-held-module-neocloud-kv" % slug(a))).to_be_visible()
    expect(ui.t("revision-row-%s" % slug(b))).to_have_attribute("data-live", "true")  # the live one keeps running
    assert node.app(app).data == "B"
    ui.t("revision-row-%s-accept" % slug(a)).click()
    expect(row).to_have_attribute("data-live", "true")
    expect(row).to_have_attribute("data-held", "false")
    assert node.wait_app(app, lambda r: r.data == "A")
    assert "neocloud:kv" in node.grants(app)["granted"]

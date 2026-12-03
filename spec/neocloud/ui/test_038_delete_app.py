"""Story 038: Delete an app (the console's action on an app's Overview)."""
import pytest
from playwright.sync_api import expect

from neocloud.helpers import HTTP, routed
from neocloud.ui.helpers import deploy

STORY = "038"
PLAIN = routed('return "hi"', 'local _ = 0')


@pytest.mark.story("neocloud", STORY, ac=5)
def test_delete_asks_for_the_apps_name_and_removes_the_app(ui, node):
    """The console deletes an app from its Overview, confirmed by typing the app's name."""
    app = node.unique("bye")
    deploy(node, app, {"main.luau": PLAIN})
    ui.open_app(app)
    ui.t("overview-delete").click()
    expect(ui.t("delete-app-dialog")).to_be_visible()
    expect(ui.t("delete-app-dialog-message")).to_contain_text(app)
    expect(ui.t("delete-app-dialog-confirm")).to_be_disabled()
    ui.t("delete-app-dialog-name").fill("not-the-name")
    expect(ui.t("delete-app-dialog-confirm")).to_be_disabled()
    ui.t("delete-app-dialog-cancel").click()
    expect(ui.t("delete-app-dialog")).to_have_count(0)
    assert node.get("/api/apps/%s/grants" % app).status == 200, "cancelling must not delete"
    ui.t("overview-delete").click()
    ui.t("delete-app-dialog-name").fill(app)
    ui.t("delete-app-dialog-confirm").click()
    expect(ui.t("projects-page")).to_be_visible()
    assert node.get("/api/apps/%s/grants" % app).status == 404


@pytest.mark.story("neocloud", STORY, ac=3)
def test_an_app_others_bind_is_refused_in_the_dialog_until_forced(ui, node):
    """...refused while another app has an authorized exact reference, naming them, unless forced (the console offers Delete anyway)."""
    owner, user = node.unique("owner"), node.unique("user")
    deploy(node, owner, {"main.luau": PLAIN}, resources={"kv": {"shared": {"share": "*"}}})
    deploy(node, user, {"main.luau": PLAIN}, apis=HTTP + ["neocloud:kv"], resource_allowlist=[f"kv://{owner}/shared"])
    ui.open_app(owner)
    ui.t("overview-delete").click()
    ui.t("delete-app-dialog-name").fill(owner)
    ui.t("delete-app-dialog-confirm").click()
    expect(ui.t("delete-app-dialog-blocked")).to_contain_text(user)
    assert node.get("/api/apps/%s/grants" % owner).status == 200
    ui.t("delete-app-dialog-force").click()
    expect(ui.t("projects-page")).to_be_visible()
    assert node.get("/api/apps/%s/grants" % owner).status == 404
    assert node.get("/api/apps/%s/grants" % user).status == 200

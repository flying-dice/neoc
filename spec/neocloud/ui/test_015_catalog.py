"""Stories 015-019 as the console shows them: add from releases, the webhook and Sync now, auto-deploy or pick the version,
a held release and its approval, changing the source (also 006 AC4: a held release can be previewed)."""
import re

import pytest
from playwright.sync_api import expect


def add_from(ui, kind):
    """Open Add project at the top right of Projects and choose a release host: its form is the only one shown."""
    ui.t("add-project").click()
    ui.t("add-project-source-" + kind).click()
    expect(ui.t("add-from-releases-form")).to_have_attribute("data-kind", kind)


@pytest.mark.story("neocloud", "015", ac=1)
def test_add_from_releases_takes_the_apps_name_host_repository_token_asset_and_auto_deploy(ui_source, catalog):
    """Projects' Add project dialog offers GitHub Releases and GitLab Releases as separate choices. Each form takes an app
    name, a host (empty means github.com or gitlab.com; a self-hosted GitHub or GitLab is given by its URL), the
    repository or its URL, an optional token, an asset pattern and an explicit deployment policy, each field with a
    visible label."""
    app = catalog.node.unique("added")
    catalog.publish(app, "v1.0.0")
    ui = ui_source.goto("#/")
    add_from(ui, "gitlab")
    expect(ui.t("add-from-releases-host")).to_have_attribute("placeholder", re.compile("gitlab.com"))
    expect(ui.t("add-from-releases-location")).to_have_attribute("placeholder", re.compile("group/project"))
    ui.t("add-from-releases-back").click()
    ui.t("add-project-source-github").click()
    expect(ui.t("add-from-releases-form")).to_have_attribute("data-kind", "github")
    expect(ui.t("add-from-releases-host")).to_have_attribute("placeholder", re.compile("github.com"))
    for part, label in (("name", "App name"), ("host", "Host"), ("location", "Repository"), ("token", "Token"),
                        ("asset", "Asset pattern"), ("auto-deploy", "Automatically")):
        expect(ui.t("add-from-releases-" + part)).to_have_accessible_name(re.compile("^" + label))
        expect(ui.t("add-from-releases-%s-label" % part)).to_be_visible()  # the label is on screen, not only announced
    ui.t("add-from-releases-name").fill(app)
    ui.t("add-from-releases-host").fill(catalog.hosts.gh_origin)  # a self-hosted host, by its URL
    ui.t("add-from-releases-location").fill("acme/apps")
    ui.t("add-from-releases-token").fill(catalog.hosts.GH_TOKEN)
    ui.t("add-from-releases-asset").fill("%s-*.tar.gz" % app)
    expect(ui.t("add-from-releases-auto-deploy")).not_to_be_checked()
    expect(ui.t("add-from-releases-manual")).not_to_be_checked()
    expect(ui.t("add-from-releases-submit")).to_be_disabled()
    ui.t("add-from-releases-auto-deploy").check()
    ui.t("add-from-releases-back").click()
    ui.t("add-project-source-github").click()
    expect(ui.t("add-from-releases-name")).to_have_value(app)
    expect(ui.t("add-from-releases-location")).to_have_value("acme/apps")
    expect(ui.t("add-from-releases-auto-deploy")).to_be_checked()
    expect(ui.t("add-from-releases-token")).to_have_value("")
    ui.t("add-from-releases-token").fill(catalog.hosts.GH_TOKEN)
    ui.t("add-from-releases-submit").click()
    expect(ui.t("releases-page")).to_be_visible()  # the new app's Releases page opens
    expect(ui.t("source-location")).to_contain_text("acme/apps")
    ui.goto("#/")
    ui.t("projects-search").fill(app)
    expect(ui.t("project-card-%s-source" % app)).to_contain_text("acme/apps")
    view = catalog.view(app)
    assert view["location"] == "acme/apps" and view["auto_deploy"] is True and view["asset"] == "%s-*.tar.gz" % app


@pytest.mark.story("neocloud", "015", ac=2)
@pytest.mark.story("neocloud", "031", ac=5)
def test_a_wrong_token_is_reported_before_anything_is_stored(ui_source, catalog):
    """The host, repository and token are checked before anything is stored; a failure says which of them is wrong.
    (031: a failed add keeps the form open with what was typed and the failure; opening the dialog again starts at the
    choice, with no earlier failure or token.)"""
    app = catalog.node.unique("badtoken")
    catalog.publish(app, "v1.0.0")
    ui = ui_source.goto("#/")
    add_from(ui, "github")
    ui.t("add-from-releases-name").fill(app)
    ui.t("add-from-releases-host").fill(catalog.hosts.gh_origin)
    ui.t("add-from-releases-location").fill("acme/apps")
    ui.t("add-from-releases-token").fill("not-the-token")
    ui.t("add-from-releases-manual").check()
    ui.t("add-from-releases-submit").click()
    failure = ui.t("add-from-releases-form-failure")
    expect(failure).to_be_visible()
    expect(failure).to_contain_text("token")
    assert catalog.node.get("/api/apps/%s/source" % app).status == 404, "nothing was stored"
    expect(ui.t("add-from-releases-form")).to_be_visible()  # still in the form, to correct and send again
    expect(ui.t("add-from-releases-name")).to_have_value(app)
    expect(ui.t("add-from-releases-location")).to_have_value("acme/apps")
    expect(ui.t("add-from-releases-token")).to_have_value("not-the-token")
    expect(ui.t("add-from-releases-submit")).to_be_enabled()
    ui.page.keyboard.press("Escape")
    expect(ui.t("add-project-dialog")).to_have_count(0)
    ui.t("add-project").click()  # opened again: at the choice, nothing left over
    expect(ui.t("add-project-choice")).to_be_visible()
    expect(ui.t("add-from-releases-form-failure")).to_have_count(0)
    ui.t("add-project-source-github").click()
    expect(ui.t("add-from-releases-token")).to_have_value("")
    expect(ui.t("add-from-releases-name")).to_have_value("")
    expect(ui.t("add-from-releases-form-failure")).to_have_count(0)
    ui.page.keyboard.press("Escape")
    ui.t("projects-search").fill(app)
    expect(ui.t("project-card-%s" % app)).to_have_count(0)


@pytest.mark.story("neocloud", "015", ac=6)
def test_an_app_added_from_releases_is_a_draft_and_its_first_release_that_declares_modules_waits(ui_source, catalog):
    """An app added from releases is a draft, not served, until a release is live; a first release that declares modules
    waits for approval."""
    app = catalog.node.unique("draft")
    catalog.publish(app, "v1.0.0", apis=["neocloud:http", "neocloud:kv"])
    assert catalog.add(app).status == 200
    ui = ui_source.goto("#/")
    ui.t("projects-search").fill(app)
    expect(ui.t("project-card-%s" % app)).to_have_attribute("data-live", "false")
    expect(ui.t("project-card-%s-state" % app)).to_contain_text("Draft")
    expect(ui.t("project-card-%s-held" % app)).to_contain_text("v1.0.0 needs approval")
    assert catalog.node.app(app).status != 200


@pytest.mark.story("neocloud", "018", ac=2)
@pytest.mark.story("neocloud", "018", ac=5)
@pytest.mark.story("neocloud", "006", ac=4)
def test_a_held_release_lists_its_extra_modules_and_is_accepted_from_the_releases_page(ui_source, catalog):
    """A release declaring more is shown as needing approval, with the extra modules listed, and is not deployed.  Approval
    can be given from the Releases page.  (006: a held release is stored as a revision and can be previewed.)"""
    app = catalog.node.unique("held")
    catalog.publish(app, "v1.0.0", apis=["neocloud:http", "neocloud:kv"])
    catalog.add(app)
    ui = ui_source.open_app(app, "releases")
    row = ui.t("releases-row-v1-0-0")
    expect(row).to_have_attribute("data-status", "needs-approval")
    expect(ui.t("releases-row-v1-0-0-status")).to_contain_text("needs approval")
    expect(ui.t("releases-row-v1-0-0-held-module-neocloud-kv")).to_be_visible()
    expect(ui.t("releases-row-v1-0-0-held-module-neocloud-http")).to_be_visible()
    assert catalog.node.app(app).status != 200, "held: not deployed"
    assert "%s@" % app in ui.t("releases-row-v1-0-0-open").get_attribute("href"), "a held release can be previewed"
    ui.t("releases-row-v1-0-0-accept").click()
    expect(row).to_have_attribute("data-status", "deployed")
    expect(ui.t("releases-row-v1-0-0-live")).to_be_visible()
    assert catalog.node.wait_app(app, lambda r: r.data == "v1.0.0")
    assert set(catalog.node.grants(app)["granted"]) == {"neocloud:http", "neocloud:kv"}


@pytest.mark.story("neocloud", "018", ac=3)
@pytest.mark.story("neocloud", "018", ac=6)
def test_the_live_version_keeps_running_while_a_release_is_held_and_only_the_newest_held_one_waits(ui_source, catalog):
    """The live version keeps running while a release is held.  Only the newest held release waits: an older held release
    is superseded, though a person can still deploy it by hand."""
    app = catalog.node.unique("keep")
    catalog.publish(app, "v1.0.0")
    catalog.add(app)
    assert catalog.node.post("/api/apps/%s/source/releases/v1.0.0/accept" % app).status in (200, 201)
    catalog.publish(app, "v1.1.0", apis=["neocloud:http", "neocloud:kv"])
    catalog.sync(app)
    ui = ui_source.open_app(app, "releases")
    expect(ui.t("releases-row-v1-1-0")).to_have_attribute("data-status", "needs-approval")
    expect(ui.t("source-live-tag")).to_have_text("v1.0.0")
    expect(ui.t("source-held")).to_contain_text("v1.1.0 needs approval")
    assert catalog.node.app(app).data == "v1.0.0"
    catalog.publish(app, "v1.2.0", apis=["neocloud:http", "neocloud:kv", "neocloud:cache"])
    catalog.sync(app)
    ui.reopen()
    expect(ui.t("releases-row-v1-2-0")).to_have_attribute("data-status", "needs-approval")
    expect(ui.t("releases-row-v1-1-0")).to_have_attribute("data-status", "superseded")
    expect(ui.t("releases-row-v1-1-0-superseded")).to_contain_text("still deploy this one by hand")
    expect(ui.t("releases-row-v1-1-0-deploy")).to_be_visible()


@pytest.mark.story("neocloud", "017", ac=2)
@pytest.mark.story("neocloud", "017", ac=6)
def test_with_auto_deploy_off_a_newer_version_is_shown_and_every_release_offers_deploy_and_preview(ui_source, catalog):
    """With it off, nothing goes live by itself and the project card and Releases page show that a newer version exists.
    With auto-deploy off, every release offers Deploy and Preview so a person picks the version."""
    app = catalog.node.unique("manual")
    catalog.publish(app, "v1.0.0", apis=[])
    catalog.add(app, auto_deploy=False)
    catalog.publish(app, "v1.1.0", apis=[])
    catalog.sync(app)
    assert catalog.view(app)["live"] is None, "nothing went live by itself"
    ui = ui_source.goto("#/")
    ui.t("projects-search").fill(app)
    expect(ui.t("project-card-%s-update" % app)).to_contain_text("v1.1.0")
    expect(ui.t("project-card-%s-state" % app)).to_contain_text("Draft")
    ui.open_app(app, "releases")
    expect(ui.t("source-update")).to_contain_text("v1.1.0")
    for tag in ("v1-0-0", "v1-1-0"):
        expect(ui.t("releases-row-%s-deploy" % tag)).to_be_visible()
        expect(ui.t("releases-row-%s-preview" % tag)).to_be_visible()
    ui.t("releases-row-v1-0-0-deploy").click()
    expect(ui.t("releases-row-v1-0-0")).to_have_attribute("data-status", "deployed")
    assert catalog.view(app)["live"] == "v1.0.0"


@pytest.mark.story("neocloud", "016", ac=1)
def test_each_app_shows_a_webhook_url_with_its_secret_masked(ui_source, catalog):
    """Each app has a webhook URL containing a secret (the console shows it masked, with a copy button)."""
    app = catalog.node.unique("hook")
    catalog.publish(app, "v1.0.0", apis=[])
    catalog.add(app)
    ui = ui_source.open_app(app, "releases")
    expect(ui.t("webhook-card")).to_be_visible()
    shown = ui.t("webhook-url-text")
    expect(shown).to_contain_text("/api/webhooks/%s/" % app)
    expect(shown).to_contain_text("•")
    secret = catalog.view(app)["webhook"]["path"].rsplit("/", 1)[1]
    assert secret not in ui.page.content(), "the secret is not on the page"
    expect(ui.t("webhook-url-button")).to_be_visible()


@pytest.mark.story("neocloud", "016", ac=3)
def test_sync_now_fetches_immediately(ui_source, catalog):
    """Sync now fetches immediately."""
    app = catalog.node.unique("syncnow")
    catalog.publish(app, "v1.0.0", apis=[])
    catalog.add(app, auto_deploy=False)
    ui = ui_source.open_app(app, "releases")
    expect(ui.t("releases-row-v1-0-0")).to_be_visible()
    catalog.publish(app, "v1.1.0", apis=[])
    ui.t("source-sync").click()
    expect(ui.t("releases-row-v1-1-0")).to_be_visible(timeout=8_000)  # polling would take up to 10 s


@pytest.mark.story("neocloud", "019", ac=1)
@pytest.mark.story("neocloud", "019", ac=3)
def test_changing_the_source_without_a_token_keeps_it_and_a_bad_change_is_refused(ui_source, catalog):
    """Saving without a token keeps the stored one.  The change is checked as on add and the live revision is untouched."""
    app = catalog.node.unique("move")
    catalog.publish(app, "v1.0.0", apis=[])
    catalog.add(app)
    live = catalog.view(app)["live"]
    assert live == "v1.0.0"
    ui = ui_source.open_app(app, "releases")
    ui.t("source-change").click()
    expect(ui.t("source-edit-location")).to_have_value("acme/apps")
    ui.t("source-edit-save").click()  # unchanged, no token typed: kept
    expect(ui.t("source-edit-form")).to_have_count(0)
    assert catalog.view(app)["token"] is True
    ui.t("source-change").click()
    ui.t("source-edit-location").fill("acme/secret")
    ui.t("source-edit-save").click()
    expect(ui.t("releases-page-error")).to_be_visible()
    expect(ui.t("source-edit-form")).to_be_visible()  # stays open with the refusal
    assert catalog.view(app)["live"] == live and catalog.view(app)["location"] == "acme/apps"
    ui.t("source-edit-cancel").click()
    expect(ui.t("source-edit-form")).to_have_count(0)


@pytest.mark.story("neocloud", "019", ac=4)
def test_remove_token_and_remove_from_catalog(ui_source, catalog):
    """Removing the app from the catalog stops following releases and keeps the app running.  (Remove token: asked of a private
    repository it is refused with the reason and the token stays.)"""
    app = catalog.node.unique("leave")
    catalog.publish(app, "v1.0.0")
    catalog.add(app)
    assert catalog.node.post("/api/apps/%s/source/releases/v1.0.0/accept" % app).status in (200, 201)
    ui = ui_source.open_app(app, "releases")
    # The fake host's repository is private, so dropping the token is refused like any source change (019 AC3); a public
    # repository (where Remove token succeeds) is not something the shared fake host can play.
    ui.t("source-remove-token").click()
    expect(ui.t("releases-page-error")).to_contain_text("needs a token")
    assert catalog.view(app)["token"] is True
    ui.t("source-remove").click()
    expect(ui.t("projects-page")).to_be_visible()  # back to Projects: the app is a direct app now
    ui.t("projects-search").fill(app)
    expect(ui.t("project-card-%s" % app)).to_have_attribute("data-live", "true")
    expect(ui.t("project-card-%s-source" % app)).to_have_count(0)
    assert catalog.node.get("/api/apps/%s/source" % app).status == 404
    assert catalog.node.app(app).data == "v1.0.0", "the app keeps running"

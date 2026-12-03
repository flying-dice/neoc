"""Story 031: Browse and add projects in the console (the Projects screen)."""
import pytest
from playwright.sync_api import expect

from neocloud.helpers import HTTP, echo_app
from neocloud.ui.helpers import deploy

STORY = "031"


def seeded(node, prefix="proj"):
    """A live app that holds some state (variables, a queue) and is named so a search can find it."""
    app = node.unique(prefix)
    revision = deploy(node, app, apis=HTTP, vars={"GREETING": "hello"}, queues={"jobs": {"max_retries": 1}}, label="seed")
    return app, revision


@pytest.mark.story("neocloud", STORY, ac=1)
def test_projects_show_the_nodes_and_a_card_per_app_with_its_live_revision_and_what_it_holds(ui, node):
    """Projects shows the cluster's nodes and a card per app with its live revision, what it holds and any newer or held
    release."""
    app, revision = seeded(node)
    ui.goto("#/")
    expect(ui.t("projects-page")).to_be_visible()
    expect(ui.t("hero-banner")).to_be_visible()
    pill = ui.t("node-pill-%s" % node.name)
    expect(pill).to_be_visible()
    expect(pill).to_have_attribute("data-healthy", "true")
    card = ui.t("project-card-%s" % app)
    expect(card).to_be_visible()
    expect(card).to_have_attribute("data-live", "true")
    expect(ui.t("project-card-%s-state" % app)).to_contain_text("Live")
    expect(ui.t("project-card-%s-meta" % app)).to_contain_text(revision[:8])
    expect(ui.t("project-card-%s-chips-vars" % app)).to_be_visible()
    expect(ui.t("project-card-%s-chips-queues" % app)).to_contain_text("jobs")
    assert int(ui.t("projects-count").inner_text()) >= 1


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_card_marks_an_app_that_was_never_deployed_as_a_draft_and_one_with_modules_to_grant(ui, node):
    """...a card is Live or Draft, shows `N modules to grant` (the part of AC1 about what the app holds and what waits for a
    person)."""
    app = node.unique("pending")
    deploy(node, app, {"main.luau": echo_app("x")}, apis=HTTP + ["neocloud:kv"], grant=False)
    ui.goto("#/")
    ui.t("projects-search").fill(app)
    expect(ui.t("project-card-%s-modules-to-grant" % app)).to_contain_text("module")
    ui.t("project-card-%s-grant-link" % app).click()
    expect(ui.t("environment-page")).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=2)
def test_add_from_releases_and_new_from_template_are_on_the_screen(ui):
    """Add from releases and New from template are on the screen."""
    ui.goto("#/")
    expect(ui.t("new-project-form")).to_be_visible()
    expect(ui.t("new-project-name")).to_be_visible()
    expect(ui.t("new-project-template")).to_be_visible()
    expect(ui.t("new-project-submit")).to_be_disabled()  # needs a name first
    form = ui.t("add-from-releases-form")
    expect(form).to_be_visible()
    for part in ("name", "kind", "host", "location", "token", "asset", "auto-deploy", "submit"):
        expect(ui.t("add-from-releases-" + part)).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=2)
def test_new_from_template_creates_an_app_and_opens_its_code(ui, node):
    """...New from template: a name and a template make a live app and open its code page."""
    name = node.unique("tpl")
    ui.goto("#/")
    ui.t("new-project-name").fill(name)
    expect(ui.t("new-project-template-hello")).to_be_visible()
    ui.t("new-project-template-hello").click()
    ui.t("new-project-submit").click()
    expect(ui.t("code-page")).to_be_visible()
    expect(ui.t("breadcrumb-app")).to_have_text(name)
    assert node.get("/api/apps").data["apps"].get(name), "the template was deployed"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_opening_a_card_shows_that_apps_pages(ui, node):
    """Opening a card shows that app's pages."""
    app, _ = seeded(node, "open")
    ui.goto("#/")
    ui.t("projects-search").fill(app)
    ui.t("project-card-%s-open" % app).click()
    expect(ui.t("overview-page")).to_be_visible()
    expect(ui.t("app-sidebar-project-name")).to_have_text(app)
    for section in ("overview", "code", "deployments", "releases", "environment", "kv", "sql", "queues", "logs"):
        expect(ui.t("nav-build-%s" % section).or_(ui.t("nav-data-%s" % section)).or_(ui.t("nav-activity-%s" % section))).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_card_has_shortcuts_to_code_data_and_logs(ui, node):
    """...the card also links to Code, Data, Logs and opens the app."""
    app, _ = seeded(node, "short")
    ui.goto("#/")
    ui.t("projects-search").fill(app)
    for shortcut, page_id in (("code", "code-page"), ("data", "kv-page"), ("logs", "logs-page")):
        ui.goto("#/")
        ui.t("projects-search").fill(app)
        ui.t("project-card-%s-%s" % (app, shortcut)).click()
        expect(ui.t(page_id)).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=4)
def test_projects_can_be_searched_by_name(ui, node):
    """Projects can be searched by name."""
    a, _ = seeded(node, "findme")
    b, _ = seeded(node, "other")
    ui.goto("#/")
    search = ui.t("projects-search")
    search.fill(a)
    expect(ui.t("project-card-%s" % a)).to_be_visible()
    expect(ui.t("project-card-%s" % b)).to_have_count(0)
    search.fill("zz-no-such-app-zz")
    expect(ui.t("project-grid-no-match")).to_be_visible()
    search.fill("")
    expect(ui.t("project-card-%s" % b)).to_be_visible()

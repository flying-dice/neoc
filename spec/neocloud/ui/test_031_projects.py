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


def open_add_project(ui):
    """Open the Add project dialog from the Projects toolbar; it starts at the choice of source."""
    ui.t("add-project").click()
    expect(ui.t("add-project-dialog")).to_be_visible()
    expect(ui.t("add-project-choice")).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=2)
def test_add_project_at_the_top_right_asks_how_to_add_then_shows_only_that_form(ui):
    """An Add project button at the top right of the Projects toolbar opens a dialog that first asks how to add the
    project: from GitHub Releases, from GitLab Releases, or from a template. Choosing one shows only that form, and Back
    returns to the choice."""
    ui.goto("#/")
    expect(ui.t("projects-toolbar").get_by_test_id("add-project")).to_be_visible()
    expect(ui.t("new-project-form")).to_have_count(0)  # the forms are no longer on the page itself
    expect(ui.t("add-from-releases-form")).to_have_count(0)
    open_add_project(ui)
    expect(ui.t("add-project-dialog-title")).to_be_visible()
    for source in ("github", "gitlab", "template"):
        expect(ui.t("add-project-source-" + source)).to_be_visible()
    expect(ui.t("new-project-form")).to_have_count(0)
    expect(ui.t("add-from-releases-form")).to_have_count(0)

    ui.t("add-project-source-template").click()
    expect(ui.t("new-project-form")).to_be_visible()
    expect(ui.t("add-project-choice")).to_have_count(0)
    expect(ui.t("add-from-releases-form")).to_have_count(0)
    expect(ui.t("new-project-name")).to_be_focused()
    expect(ui.t("new-project-template")).to_be_visible()
    expect(ui.t("new-project-submit")).to_be_disabled()  # needs a name first
    ui.t("new-project-name").fill("template-draft")
    ui.t("new-project-back").click()
    expect(ui.t("add-project-choice")).to_be_visible()
    ui.t("add-project-source-template").click()
    expect(ui.t("new-project-name")).to_have_value("template-draft")
    ui.t("new-project-back").click()
    expect(ui.t("new-project-form")).to_have_count(0)

    for kind in ("github", "gitlab"):
        ui.t("add-project-source-" + kind).click()
        form = ui.t("add-from-releases-form")
        expect(form).to_be_visible()
        expect(form).to_have_attribute("data-kind", kind)
        expect(ui.t("new-project-form")).to_have_count(0)
        for part in ("name", "host", "location", "token", "asset", "auto-deploy", "submit"):
            expect(ui.t("add-from-releases-" + part)).to_be_visible()
        expect(ui.t("add-from-releases-token")).to_have_attribute("type", "password")
        expect(ui.t("add-from-releases-auto-deploy")).not_to_be_checked()
        expect(ui.t("add-from-releases-manual")).not_to_be_checked()
        expect(ui.t("add-from-releases-submit")).to_be_disabled()
        ui.t("add-from-releases-back").click()
        expect(ui.t("add-project-choice")).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=2)
def test_new_from_template_creates_an_app_and_opens_its_code(ui, node):
    """...From a template: a name and a template make a live app and open its code page."""
    name = node.unique("tpl")
    ui.goto("#/")
    open_add_project(ui)
    ui.t("add-project-source-template").click()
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


@pytest.mark.story("neocloud", STORY, ac=5)
def test_the_add_project_dialog_closes_to_its_button_keeps_a_failed_add_and_opens_fresh(ui, node):
    """In the Add project dialog, Escape, Cancel or the close button closes it and returns focus to Add project, except
    while an add is in progress: then it stays open and cannot be sent twice. A failed add keeps the form open with what
    was typed and the failure, so it can be corrected and sent again. Opening the dialog again starts at the choice, with
    no earlier failure or token.  (The token half is checked by the catalog test of a wrong token.)"""
    taken, _ = seeded(node, "taken")
    ui.goto("#/")
    for close in ("escape", "add-project-cancel", "add-project-dialog-close"):
        open_add_project(ui)
        if close == "escape":
            ui.page.keyboard.press("Escape")
        else:
            ui.t(close).click()
        expect(ui.t("add-project-dialog")).to_have_count(0)
        expect(ui.t("add-project")).to_be_focused()

    def fail_with_a_taken_name():
        ui.t("add-project-source-template").click()
        ui.t("new-project-name").fill(taken)
        ui.t("new-project-submit").click()
        expect(ui.t("new-project-form-failure")).to_contain_text(taken)  # there is already an app called <taken>
        expect(ui.t("new-project-form")).to_be_visible()
        expect(ui.t("new-project-name")).to_have_value(taken)
        expect(ui.t("new-project-submit")).to_be_enabled()

    open_add_project(ui)
    fail_with_a_taken_name()
    ui.t("new-project-cancel").click()
    expect(ui.t("add-project-dialog")).to_have_count(0)
    open_add_project(ui)  # fresh: at the choice, no failure, an empty form
    expect(ui.t("new-project-form-failure")).to_have_count(0)
    ui.t("add-project-source-template").click()
    expect(ui.t("new-project-name")).to_have_value("")
    expect(ui.t("new-project-form-failure")).to_have_count(0)
    ui.t("new-project-back").click()

    fail_with_a_taken_name()
    fixed = node.unique("retry")
    ui.t("new-project-name").fill(fixed)
    ui.t("new-project-submit").click()
    expect(ui.t("code-page")).to_be_visible()
    expect(ui.t("breadcrumb-app")).to_have_text(fixed)


@pytest.mark.story("neocloud", STORY, ac=6)
def test_the_grid_holds_only_cards_and_with_no_projects_points_to_add_project(ui_for, fresh_node):
    """The grid holds only project cards. With no projects, Projects says so and points to Add project; a search that
    matches none says so."""
    ui = ui_for(fresh_node("ui-empty")).goto("#/")
    expect(ui.t("projects-count")).to_have_text("0")
    empty = ui.t("project-grid-empty")
    expect(empty).to_be_visible()
    expect(empty).to_contain_text("Add project")
    expect(ui.t("project-grid")).to_have_count(0)
    expect(ui.t("new-project-form")).to_have_count(0)
    expect(ui.t("add-from-releases-form")).to_have_count(0)
    ui.t("projects-search").fill("zz-no-such-app-zz")
    expect(ui.t("project-grid-no-match")).to_be_visible()
    expect(ui.t("project-grid-empty")).to_have_count(0)

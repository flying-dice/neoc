"""Story 012: Review and change an app's modules on the Environment page (also 011 AC7, 013 AC4, 030 AC4: what the page shows)."""
import pytest
from playwright.sync_api import expect

from neocloud.helpers import HTTP, echo_app
from neocloud.ui.helpers import deploy

STORY = "012"
KV = "neocloud:kv"
SQL = "neocloud:sql"


def app_with_pending(node, prefix="env"):
    """http and kv granted; sql declared by a later revision and left pending."""
    app = node.unique(prefix)
    deploy(node, app, {"main.luau": echo_app("v1")}, apis=HTTP + [KV])
    deploy(node, app, {"main.luau": echo_app("v2")}, apis=HTTP + [KV, SQL], grant=False)
    grants = node.grants(app)
    assert KV in grants["granted"] and SQL in grants["pending"], grants
    return app


def granted(node, app):
    return node.grants(app)["granted"]


@pytest.mark.story("neocloud", STORY, ac=1)
def test_modules_are_listed_as_declared_and_granted_with_pending_ones_marked(ui, node):
    """The Environment page lists the app's modules as declared and granted, with any that are declared but pending marked."""
    app = app_with_pending(node)
    ui.open_app(app, "environment")
    expect(ui.t("modules-card")).to_be_visible()
    for module in ("neocloud-http", "neocloud-kv"):
        row = ui.t("module-row-" + module)
        expect(row).to_be_visible()
        expect(row).to_have_attribute("data-waiting", "false")
        expect(ui.t("module-row-%s-remove" % module)).to_be_visible()
    pending = ui.t("module-row-neocloud-sql")
    expect(pending).to_have_attribute("data-waiting", "true")
    expect(ui.t("module-row-neocloud-sql-requested")).to_be_visible()
    expect(ui.t("module-row-neocloud-sql-grant")).to_be_visible()
    expect(ui.t("module-row-neocloud-kv-requested")).to_be_visible()  # declared and granted: still marked as asked for


@pytest.mark.story("neocloud", STORY, ac=2)
def test_adding_a_module_opens_a_dialog_with_a_search_box_and_grouped_modules(ui, node):
    """Adding a module opens a dialog with a search box and the offered modules grouped (Platform, Standard, Library, Vendor,
    Native)."""
    app = app_with_pending(node)
    ui.open_app(app, "environment")
    expect(ui.t("add-module-dialog")).to_have_count(0)
    ui.t("modules-card-add").click()
    expect(ui.t("add-module-dialog")).to_be_visible()
    expect(ui.t("add-module-dialog-search")).to_be_visible()
    expect(ui.t("add-module-dialog-group-platform")).to_contain_text("Platform")
    expect(ui.t("add-module-dialog-group-std")).to_contain_text("Standard")
    expect(ui.t("add-module-dialog-group-lib")).to_contain_text("Library")


@pytest.mark.story("neocloud", STORY, ac=3)
def test_typing_narrows_the_list_and_only_modules_the_app_lacks_are_offered(ui, node):
    """Typing in the search box narrows the list by words in a module's name or summary; the dialog lists only modules the app
    does not have yet."""
    app = app_with_pending(node)
    ui.open_app(app, "environment")
    ui.t("modules-card-add").click()
    options = ui.page.locator('[data-testid^="add-module-dialog-option-"]')
    expect(options.first).to_be_visible()
    everything = options.count()
    assert everything > 3
    for lacking_nothing in ("neocloud-http", "neocloud-kv", "neocloud-sql"):  # granted or declared: not offered again
        expect(ui.t("add-module-dialog-option-" + lacking_nothing)).to_have_count(0)
    ui.t("add-module-dialog-search").fill("queue")
    expect(ui.t("add-module-dialog-option-neocloud-queue")).to_be_visible()
    expect(options).not_to_have_count(everything)
    assert options.count() >= 1
    ui.t("add-module-dialog-search").fill("zzzz no such module zzzz")
    expect(options).to_have_count(0)
    expect(ui.t("add-module-dialog-empty")).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=4)
def test_removing_a_module_asks_naming_the_app_and_the_module(ui, node):
    """Removing a module asks for confirmation naming the app and the module."""
    app = app_with_pending(node)
    ui.open_app(app, "environment")
    ui.t("module-row-neocloud-kv-remove").click()
    dialog = ui.t("remove-module-dialog")
    expect(dialog).to_be_visible()
    expect(ui.t("remove-module-dialog-message")).to_contain_text(app)
    expect(ui.t("remove-module-dialog-message")).to_contain_text(KV)
    ui.t("remove-module-dialog-cancel").click()
    expect(dialog).to_have_count(0)
    assert KV in granted(node, app), "cancelling must not revoke"
    ui.t("module-row-neocloud-kv-remove").click()
    ui.t("remove-module-dialog-confirm").click()
    expect(dialog).to_have_count(0)
    expect(ui.t("module-row-neocloud-kv-remove")).to_have_count(0)  # now only asked for and not granted
    assert KV not in node.grants(app)["granted"]


@pytest.mark.story("neocloud", STORY, ac=5)
def test_the_page_never_shows_one_long_list_of_every_module(ui, node):
    """The page never shows one long unfiltered list of every module."""
    app = app_with_pending(node)
    ui.open_app(app, "environment")
    expect(ui.t("modules-card-list")).to_be_visible()
    shown = ui.t("modules-card-list").locator("> li").count()
    offered = len(node.grants(app)["offered"])
    assert offered > 10 and shown <= 4, "the page lists %d of the %d offered modules" % (shown, offered)
    expect(ui.t("add-module-dialog-list")).to_have_count(0)


@pytest.mark.story("neocloud", STORY, ac=6)
@pytest.mark.story("neocloud", "011", ac=7)
def test_history_shows_who_made_each_change_and_a_console_grant_is_recorded_as_console(ui, node):
    """The Environment page shows, per app, the history of changes to its modules with who or what made each (`mcp`,
    `console`, `cli`, `dev`, `install`).  (011: every grant, revoke and acceptance is logged with who made it.)"""
    app = app_with_pending(node)
    ui.open_app(app, "environment")
    expect(ui.t("modules-history")).to_be_visible()
    expect(ui.t("grant-event-row-0")).to_be_visible()  # the deploys that granted http and kv
    ui.t("modules-card-add").click()
    ui.t("add-module-dialog-search").fill("cache")
    ui.t("add-module-dialog-option-neocloud-cache").click()
    expect(ui.t("module-row-neocloud-cache")).to_be_visible()
    expect(ui.t("grant-event-row-0-by")).to_have_text("console")
    expect(ui.t("grant-event-row-0-module")).to_have_text("neocloud:cache")
    expect(ui.t("grant-event-row-0-action")).to_contain_text("grant")
    api = node.history(app)
    assert api[0]["module"] == "neocloud:cache" and api[0]["by"] == "console"


@pytest.mark.story("neocloud", "030", ac=4)
def test_a_grant_made_through_mcp_is_shown_in_the_apps_history_as_mcp(ui, node):
    """A grant, revoke or acceptance made through MCP is recorded as made by `mcp`, in the app's log and per app in the
    console."""
    app = app_with_pending(node)
    node.mcp("grant_module", app=app, module="neocloud:cron")
    node.mcp("revoke_module", app=app, module=KV)
    ui.open_app(app, "environment")
    rows = ui.page.locator('[data-testid^="grant-event-row-"][data-testid$="-by"]')
    expect(rows.first).to_have_text("mcp")
    expect(ui.t("grant-event-row-0-module")).to_have_text(KV)
    expect(ui.t("grant-event-row-1-module")).to_have_text("neocloud:cron")
    expect(ui.t("grant-event-row-1-by")).to_have_text("mcp")


@pytest.mark.story("neocloud", STORY, ac=7)
def test_arrow_keys_move_enter_adds_and_closes_escape_closes(ui, node):
    """Arrow keys move through the dialog's results, Enter adds the highlighted module and closes it, Escape closes it."""
    app = app_with_pending(node)
    ui.open_app(app, "environment")
    ui.t("modules-card-add").click()
    options = ui.page.locator('[data-testid^="add-module-dialog-option-"]')
    expect(options.first).to_have_attribute("data-active", "true")
    search = ui.t("add-module-dialog-search")
    search.focus()
    search.press("ArrowDown")
    expect(options.nth(1)).to_have_attribute("data-active", "true")
    expect(options.first).to_have_attribute("data-active", "false")
    search.press("ArrowUp")
    expect(options.first).to_have_attribute("data-active", "true")
    search.fill("cron")
    expect(ui.t("add-module-dialog-option-neocloud-cron")).to_have_attribute("data-active", "true")
    search.press("Enter")
    expect(ui.t("add-module-dialog")).to_have_count(0)
    expect(ui.t("module-row-neocloud-cron")).to_be_visible()
    assert "neocloud:cron" in granted(node, app)
    ui.t("modules-card-add").click()
    expect(ui.t("add-module-dialog")).to_be_visible()
    ui.page.keyboard.press("Escape")
    expect(ui.t("add-module-dialog")).to_have_count(0)


@pytest.mark.story("neocloud", "013", ac=4)
def test_the_environment_page_shows_pending_modules_for_the_operator_to_grant(ui, node):
    """The Environment page shows the pending modules for the operator to grant."""
    app = app_with_pending(node)
    ui.open_app(app, "environment")
    notice = ui.t("grant-requested-notice")
    expect(notice).to_be_visible()
    expect(ui.t("grant-requested-notice-module-neocloud-sql")).to_be_visible()
    ui.t("grant-requested-notice-grant").click()
    expect(notice).to_have_count(0)
    expect(ui.t("module-row-neocloud-sql-remove")).to_be_visible()
    assert SQL in granted(node, app) and not node.grants(app)["pending"]

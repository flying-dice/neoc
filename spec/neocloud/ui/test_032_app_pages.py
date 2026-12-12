"""Story 032: Manage one app in the console (also 020 AC6, 021, 023 AC4, 028 AC1 and AC5 as seen on these pages).

The Overview request runner (AC1) and the SQL page (AC4, 022 AC4) are Gherkin features now:
crates/neocloud/console/features/032-manage-one-app-in-the-console.feature."""

from zipfile import ZipFile

import pytest
from playwright.sync_api import expect

from neocloud.helpers import HTTP, echo_app, until
from neocloud.ui.conftest import slug
from neocloud.ui.helpers import deploy, state_app

STORY = "032"
ENV_APP = ('local http = require("neocloud:http")\nlocal env = require("neocloud:env")\n'
           'http.on_request(function() return env.get("COLOR") or "no color" end)\n')


@pytest.mark.story("neocloud", STORY, ac=2)
def test_the_code_editor_deploys_and_shows_the_resulting_revision(ui, node):
    """The code editor deploys and shows the resulting revision."""
    app = node.unique("code")
    first = deploy(node, app, {"main.luau": echo_app("before")})
    ui.open_app(app, "code")
    expect(ui.t("code-page")).to_be_visible()
    ui.t("file-row-main-luau-select").click()
    expect(ui.t("file-editor-entry")).to_be_visible()
    expect(ui.t("code-toolbar-deploy")).to_be_disabled()  # nothing changed yet
    ui.t("file-editor-text").fill(echo_app("after the edit"))
    expect(ui.t("file-row-main-luau-changed")).to_be_visible()
    ui.t("code-toolbar-label").fill("from the console")
    ui.t("code-toolbar-deploy").click()
    expect(ui.t("code-toolbar-deploy")).to_be_disabled()  # deployed: clean again
    assert node.wait_app(app, lambda r: r.data == "after the edit")
    revisions = node.get("/api/apps/%s/deployments" % app).data["revisions"]
    live = next(r for r in revisions if r["active"])
    assert live["id"] != first and live["label"] == "from the console"
    ui.open_app(app, "deployments")  # and the new revision is the live one in the list
    expect(ui.t("revision-row-%s" % slug(live["id"]))).to_have_attribute("data-live", "true")


@pytest.mark.story("neocloud", STORY, ac=3)
def test_deployments_lists_revisions_with_preview_and_rollback(ui, node):
    """Deployments lists revisions with Preview and Rollback (labelled Make live)."""
    app = node.unique("revs")
    a = deploy(node, app, {"main.luau": echo_app("a")}, label="first")
    b = deploy(node, app, {"main.luau": echo_app("b")}, label="second")
    ui.open_app(app, "deployments")
    expect(ui.t("revision-row-%s" % slug(b))).to_have_attribute("data-live", "true")
    expect(ui.t("revision-row-%s" % slug(a))).to_have_attribute("data-live", "false")
    expect(ui.t("revision-row-%s-label" % slug(a))).to_contain_text("first")
    assert "%s@%s" % (app, a) in ui.t("revision-row-%s-preview" % slug(a)).get_attribute("href")
    expect(ui.t("revision-row-%s-rollback" % slug(b))).to_have_count(0)  # the live one has nothing to make live
    ui.t("revision-row-%s-rollback" % slug(a)).click()
    expect(ui.t("revision-row-%s" % slug(a))).to_have_attribute("data-live", "true")
    assert node.get("/api/apps").data["apps"][app] == a
    assert node.wait_app(app, lambda r: r.data == "a")


@pytest.mark.story("neocloud", STORY, ac=6)
def test_upload_package_deploys_the_selected_file(ui, node, tmp_path):
    app = node.unique("package")
    first = deploy(node, app, {"main.luau": echo_app("before")})
    ui.open_app(app, "deployments")
    upload = ui.t("deployments-package-file")
    submit = ui.t("deployments-package-submit")
    expect(submit).to_be_disabled()
    bad = tmp_path / "broken.zip"
    # The zip signature is valid; rejection comes from NeoCloud's package parser.
    with ZipFile(bad, "w") as package:
        package.writestr("neocloud.json", "{invalid JSON")
        package.writestr("main.luau", echo_app("must not go live"))
    upload.set_input_files(bad)
    submit.click()
    expect(ui.t("deployments-page-error")).to_be_visible()
    assert node.get("/api/apps").data["apps"][app] == first
    archive = tmp_path / "update.zip"
    with ZipFile(archive, "w") as package:
        package.writestr("neocloud.json", '{"apis":["neocloud:http","neocloud:env"]}')
        package.writestr("main.luau", echo_app("from package"))
        package.writestr("public/skipped.bin", b"\xff")
    upload.set_input_files(archive)
    ui.t("deployments-package-label").fill("uploaded archive")
    submit.click()
    notice = ui.t("deployments-page-notice")
    expect(notice).to_contain_text("Live as")
    expect(notice).to_contain_text("neocloud:env")
    expect(notice).to_contain_text("public/skipped.bin")
    assert node.wait_app(app, lambda r: r.data == "from package")
    revisions = node.get(f"/api/apps/{app}/deployments").data["revisions"]
    live = next(r for r in revisions if r["active"])
    assert live["id"] != first and live["label"] == "uploaded archive"
    expect(ui.t("revision-row-%s" % slug(live["id"]))).to_have_attribute("data-live", "true")


@pytest.mark.story("neocloud", STORY, ac=4)
def test_environment_variables_are_edited_and_saved_as_a_new_revision(ui, node):
    """Environment holds variables (saving deploys a new revision with the same code)."""
    app = node.unique("vars")
    before = deploy(node, app, {"main.luau": ENV_APP}, apis=HTTP + ["neocloud:env"], vars={"SIZE": "large"})
    ui.open_app(app, "environment")
    expect(ui.t("var-row-SIZE-name")).to_have_value("SIZE")
    ui.t("vars-add").click()
    ui.t("var-row-1-name").fill("COLOR")
    ui.t("var-row-COLOR-value").fill("teal")
    ui.t("vars-save").click()
    expect(ui.t("vars-save")).to_be_disabled()
    assert node.wait_app(app, lambda r: r.data == "teal")
    live = [r for r in node.get("/api/apps/%s/deployments" % app).data["revisions"] if r["active"]][0]
    assert live["id"] != before
    ui.reopen()  # saved: the variable is there after a reload
    expect(ui.t("var-row-COLOR-value")).to_have_value("teal")
    ui.t("var-row-COLOR-remove").click()
    expect(ui.t("var-row-COLOR-name")).to_have_count(0)
    expect(ui.t("vars-save")).to_be_enabled()


@pytest.mark.story("neocloud", STORY, ac=4)
@pytest.mark.story("neocloud", "021", ac=3)
def test_key_value_browses_keys_shows_a_whole_value_and_filters_by_prefix(ui, node):
    """Key-value browses namespaces (read-only: it lists and shows values).  (021: `list` returns keys by prefix.)"""
    app = state_app(node, "kvp")
    assert node.app(app, "/kv").data == "stored"
    ui.open_app(app, "kv")
    expect(ui.t("kv-row-greeting")).to_be_visible()
    expect(ui.t("kv-row-other:one")).to_be_visible()
    ui.t("kv-row-greeting").click()
    expect(ui.t("kv-row-greeting-value")).to_contain_text("hello kv")
    expect(ui.t("kv-row-greeting")).to_have_attribute("data-open", "true")
    ui.t("kv-prefix").fill("other:")
    expect(ui.t("kv-row-greeting")).to_have_count(0)
    expect(ui.t("kv-row-other:one-key")).to_have_text("other:one")
    ui.t("kv-prefix").fill("nothing-starts-like-this")
    expect(ui.t("kv-empty")).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=4)
@pytest.mark.story("neocloud", "023", ac=4)
def test_queues_show_dead_letters_and_redrive_puts_them_back(ui, node):
    """Queues shows dead letters and Redrive.  (023: dead letters can be listed and redriven from the console.)"""
    app = state_app(node, "dlq")
    ui.open_app(app, "queues")
    expect(ui.t("pending-row-jobs")).to_be_visible()
    expect(ui.t("dead-letters-empty")).to_be_visible()
    ui.t("send-message-queue").fill("jobs")
    ui.t("send-message-body").fill('{"task": "doomed"}')
    ui.t("send-message-submit").click()
    expect(ui.t("dead-letters-count")).to_have_text("1", timeout=60_000)  # one retry after 2 s, then the dead letter
    row = ui.page.locator('[data-testid^="dead-letter-row-"][data-testid$="-reason"]').first
    expect(row).to_contain_text("cannot process")
    ui.t("dead-letters-redrive").click()
    expect(ui.t("queues-page-notice")).to_be_visible()
    assert until(lambda: node.get("/api/apps/%s/queues" % app).status == 200, 5)


@pytest.mark.story("neocloud", STORY, ac=4)
@pytest.mark.story("neocloud", "028", ac=1)
def test_logs_are_live_and_can_be_paused_and_filtered_by_level(ui, node):
    """Logs is live.  (028: the console shows the app's logs live; logs can be filtered by level.)"""
    app = state_app(node, "logp")
    node.app(app, "/print", method="POST", data="before")
    ui.open_app(app, "logs")
    expect(ui.t("log-viewer-lines")).to_contain_text("console-line-before")
    node.app(app, "/print", method="POST", data="while-open")  # arrives without reloading the page
    expect(ui.t("log-viewer-lines")).to_contain_text("console-line-while-open", timeout=30_000)
    expect(ui.t("log-viewer-status")).to_have_attribute("data-paused", "false")
    ui.t("logs-pause").click()
    expect(ui.t("log-viewer-status")).to_have_attribute("data-paused", "true")
    ui.t("logs-pause").click()
    node.app(app, "/warn")  # a handler that raises: logged as an error
    ui.t("logs-level-error").click()
    expect(ui.t("log-viewer-lines")).to_contain_text("handler exploded on purpose", timeout=30_000)
    expect(ui.t("log-viewer-lines")).not_to_contain_text("console-line-before")
    ui.t("logs-level-all").click()
    expect(ui.t("log-viewer-lines")).to_contain_text("console-line-before")
    ui.t("logs-clear").click()
    expect(ui.t("log-viewer-empty")).to_be_visible()


@pytest.mark.story("neocloud", STORY, ac=5)
def test_releases_of_an_app_deployed_directly_says_so(ui, node):
    """Releases ... for any other app (than one installed from releases) it says the app is deployed directly."""
    app = node.unique("direct")
    deploy(node, app)
    ui.open_app(app, "releases")
    expect(ui.t("releases-page")).to_be_visible()
    expect(ui.t("not-from-releases-card")).to_contain_text("deployed directly")
    ui.t("not-from-releases-projects").click()
    expect(ui.t("projects-page")).to_be_visible()


@pytest.mark.story("neocloud", "020", ac=8)
def test_overview_shows_resource_sharing_and_allowlist(ui, node):
    """The Overview shows what an app owns, who each is shared with, and its resource allowlist."""
    owner, binder = node.unique("owner"), node.unique("binder")
    deploy(node, owner, {"main.luau": 'return { tools_echo = function(value) return value end }'},
           resources={"kv": {"catalog": {"share": [binder], "access": "read"}}}, exports={"tools_echo": {"share": "*"}})
    deploy(node, binder, apis=HTTP + ["neocloud:kv"], resource_allowlist=[f"kv://{owner}/catalog", "ipc://*/tools_*"])
    ui.open_app(owner)
    row = ui.t("resource-row-kv-catalog")
    expect(row).to_be_visible()
    expect(ui.t("resource-row-kv-catalog-sharing")).to_contain_text(binder)
    expect(ui.t("resource-row-ipc-tools-echo")).to_be_visible()
    ui.open_app(binder)
    expect(ui.t("resource-allowlist-card")).to_contain_text("ipc://*/tools_*")
    link = ui.t(f"resource-import-kv-{owner}-catalog-owner")
    expect(link).to_have_text(owner)
    link.click()
    expect(ui.t("breadcrumb-app")).to_have_text(owner)

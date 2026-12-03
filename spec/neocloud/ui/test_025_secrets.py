"""Story 025 as the Environment page shows it: secrets are set and deleted in the console and never read back."""
import pytest
from playwright.sync_api import expect

from neocloud.helpers import HTTP, until
from neocloud.ui.helpers import deploy

VALUE = "s3cr3t-value-that-must-not-show"
READS = ('local http = require("neocloud:http")\nlocal env = require("neocloud:env")\n'
         'http.on_request(function() return env.get("API_KEY") or "unset" end)\n')


@pytest.mark.story("neocloud", "025", ac=2)
@pytest.mark.story("neocloud", "025", ac=5)
def test_a_secret_is_set_and_deleted_in_the_console_and_never_shown_again(ui, node):
    """A secret's value can be set and deleted but never read back through the console, API, CLI or MCP.  Setting or deleting
    a secret applies on every node without a new revision."""
    app = node.unique("sec")
    revision = deploy(node, app, {"main.luau": READS}, apis=HTTP + ["neocloud:env"])
    assert node.app(app).data == "unset"
    ui.open_app(app, "environment")
    expect(ui.t("secrets-empty")).to_be_visible()
    expect(ui.t("secrets-set")).to_be_disabled()
    ui.t("secrets-name").fill("API_KEY")
    ui.t("secrets-value").fill(VALUE)
    expect(ui.t("secrets-value")).to_have_attribute("type", "password")
    ui.t("secrets-set").click()
    expect(ui.t("secret-row-api-key")).to_be_visible()
    expect(ui.t("secrets-value")).to_have_value("")  # cleared after saving
    assert VALUE not in ui.page.content() and VALUE not in ui.page.inner_text("body"), "the value is not on the page"
    assert node.wait_app(app, lambda r: r.data == VALUE)  # live at once...
    live = [r["id"] for r in node.get("/api/apps/%s/deployments" % app).data["revisions"] if r["active"]]
    assert live == [revision]  # ...with no new revision
    assert VALUE not in node.get("/api/apps/%s/secrets" % app).text
    ui.t("secret-row-api-key-delete").click()
    expect(ui.t("secret-row-api-key")).to_have_count(0)
    assert node.wait_app(app, lambda r: r.data == "unset")

"""Story 037 AC4 and the Settings dialog as the console shows them: the console is served without a token and asks for it."""
import pytest
from playwright.sync_api import expect


@pytest.mark.story("neocloud", "037", ac=4)
def test_the_console_loads_without_a_token_and_asks_for_it_when_the_api_answers_401(ui_for, auth_node):
    """The console and its files are served without a token; every control API route and MCP require the token when one is set
    (the console opens its token dialog by itself, and works once the token is saved)."""
    ui = ui_for(auth_node)
    auth_node.deploy("ui-guarded", grant=True)
    ui.goto("#/")
    expect(ui.t("token-dialog")).to_be_visible()  # the page itself was served; its data was refused
    expect(ui.t("site-header-cluster-status")).to_contain_text("Unreachable")
    assert auth_node.get("/api/apps", token=None).status == 401
    ui.t("token-input").fill("not-the-token")
    ui.t("token-save").click()
    expect(ui.t("token-dialog")).to_be_visible()  # still refused: asks again after the reload
    ui.t("token-input").fill(auth_node.token)
    ui.t("token-save").click()
    expect(ui.t("site-header-cluster-status")).to_contain_text("ready")
    expect(ui.t("token-dialog")).to_have_count(0)
    ui.t("projects-search").fill("ui-guarded")
    expect(ui.t("project-card-ui-guarded")).to_be_visible()
    ui.t("token-open").click()
    ui.t("token-forget").click()

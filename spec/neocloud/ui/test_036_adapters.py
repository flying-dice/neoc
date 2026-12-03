"""Story 036 as the Adapters page shows it: install, list, deactivate, activate and remove a telemetry adapter."""
import pytest
from playwright.sync_api import expect

STORY = "036"


def install(ui, name, grants="collector.example.com:443"):
    ui.t("adapter-install-name").fill(name)
    ui.t("adapter-install-grants").fill(grants)
    ui.t("adapter-install-submit").click()


@pytest.mark.story("neocloud", STORY, ac=1)
@pytest.mark.story("neocloud", STORY, ac=8)
def test_the_adapters_page_installs_an_adapter_and_lists_its_details(ui, node):
    """`POST /api/adapters`, MCP or the Adapters page installs a script with a name, the port `telemetry`, a JSON config and
    the hosts it may reach; installing a name again replaces it.  The Adapters page lists each adapter's name, port, granted
    hosts, size, install time and state."""
    name = node.unique("sink")
    ui.goto("#/adapters")
    expect(ui.t("adapters-page")).to_be_visible()
    install(ui, name)
    row = ui.t("adapter-row-%s" % name)
    expect(row).to_be_visible()
    expect(ui.t("adapter-row-%s-name" % name)).to_contain_text(name)
    expect(ui.t("adapter-row-%s-port" % name)).to_have_text("telemetry")
    expect(ui.t("adapter-row-%s-grants" % name)).to_have_text("collector.example.com:443")
    expect(ui.t("adapter-row-%s-size" % name)).to_contain_text("B")
    expect(ui.t("adapter-row-%s-installed" % name)).to_be_visible()
    expect(ui.t("adapter-row-%s-state" % name)).to_have_text("active")
    install(ui, name, grants="other.example.com:443")  # the same name again replaces
    expect(ui.t("adapter-row-%s-grants" % name)).to_have_text("other.example.com:443")
    assert [a["name"] for a in node.get("/api/adapters").data["adapters"]].count(name) == 1
    ui.t("adapter-row-%s-remove" % name).click()


@pytest.mark.story("neocloud", STORY, ac=3)
def test_an_adapter_is_deactivated_activated_and_removed(ui, node):
    """An installed adapter is active unless installed inactive; it can be deactivated, activated and removed."""
    name = node.unique("toggle")
    ui.goto("#/adapters")
    install(ui, name)
    state = ui.t("adapter-row-%s-state" % name)
    expect(state).to_have_text("active")
    ui.t("adapter-row-%s-toggle" % name).click()
    expect(state).to_have_text("inactive")
    assert [a["active"] for a in node.get("/api/adapters").data["adapters"] if a["name"] == name] == [False]
    ui.t("adapter-row-%s-toggle" % name).click()
    expect(state).to_have_text("active")
    ui.t("adapter-row-%s-remove" % name).click()
    expect(ui.t("adapter-row-%s" % name)).to_have_count(0)
    assert name not in [a["name"] for a in node.get("/api/adapters").data["adapters"]]


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_script_that_does_not_return_export_batch_is_refused_and_nothing_is_stored(ui, node):
    """A script that does not load, or does not return an `export_batch` function, is refused at install and nothing is
    stored (the page shows the refusal)."""
    name = node.unique("broken")
    ui.goto("#/adapters")
    ui.t("adapter-install-name").fill(name)
    ui.t("adapter-install-source").fill("return {}")
    ui.t("adapter-install-submit").click()
    expect(ui.t("adapters-page-error")).to_be_visible()
    expect(ui.t("adapter-row-%s" % name)).to_have_count(0)
    assert name not in [a["name"] for a in node.get("/api/adapters").data["adapters"]]

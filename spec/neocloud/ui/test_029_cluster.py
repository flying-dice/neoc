"""Stories 029, 014 AC5 and 002 AC5 as the Cluster screen shows them. These use nodes of their own (a fresh database each),
so a node that is stopped or names a native library never changes what the shared nodes report to other tests."""
import time

import pytest
from playwright.sync_api import expect

from neocloud.helpers import echo_app
from neocloud.ui.conftest import slug
from neocloud.ui.helpers import deploy


@pytest.mark.story("neocloud", "029", ac=1)
def test_each_node_is_listed_with_its_heartbeat_and_the_apps_it_has_loaded(ui, node, node_b):
    """The Cluster screen lists each node with its last heartbeat, loaded apps and native modules."""
    app = node.unique("loaded")
    deploy(node, app, {"main.luau": echo_app("x")})
    for n in (node, node_b):  # loaded on both (a node learns of a deploy by announcement, so not at the same instant)
        assert n.wait_app(app, lambda r: r.status == 200, timeout=20), n.app(app)
    ui.goto("#/cluster")
    expect(ui.t("cluster-page")).to_be_visible()
    for n in (node, node_b):
        card = ui.t("node-card-%s" % n.name)
        expect(card).to_be_visible()
        expect(ui.t("node-card-%s-heartbeat" % n.name)).to_contain_text("heartbeat")
        expect(ui.t("node-card-%s-health" % n.name)).to_have_text("healthy")
        expect(ui.t("node-card-%s-app-%s" % (n.name, slug(app)))).to_be_visible()


@pytest.mark.story("neocloud", "029", ac=2)
def test_limits_and_the_active_adapters_are_shown(ui, node):
    """Limits (call time, memory, VMs per app, idle time) and the active adapters are shown."""
    platform = node.get("/api/platform").data
    ui.goto("#/cluster")
    expect(ui.t("platform-call-budget")).to_contain_text("%s ms" % platform["limits"]["call_budget_ms"])
    expect(ui.t("platform-vm-heap")).to_contain_text("%s MiB" % platform["limits"]["vm_memory_mb"])
    expect(ui.t("platform-pool-size")).to_contain_text(str(platform["limits"]["pool_size"]))
    expect(ui.t("platform-idle-evict")).to_contain_text("%s s" % platform["limits"]["idle_evict_secs"])
    for port in platform["adapters"]:
        expect(ui.t("platform-adapter-%s" % slug(port))).to_be_visible()
        expect(ui.t("platform-adapter-%s-value" % slug(port))).not_to_be_empty()
    expect(ui.t("platform-modules")).to_be_visible()


@pytest.mark.story("neocloud", "029", ac=4)
def test_the_node_serving_the_console_is_marked(ui, node, node_b):
    """...the node serving the console is marked."""
    ui.goto("#/cluster")
    expect(ui.t("node-card-%s-serving" % node.name)).to_be_visible()
    expect(ui.t("node-card-%s-serving" % node_b.name)).to_have_count(0)


@pytest.mark.story("neocloud", "029", ac=4)
@pytest.mark.story("neocloud", "002", ac=5)
def test_a_node_that_stops_heartbeating_is_shown_as_missing(ui_for, fresh_node):
    """A node with no heartbeat for 15 seconds is shown as missing.  (002: a node that stops heartbeating is shown as lost on
    the Cluster screen within 30 seconds.)"""
    a = fresh_node("ui-live")
    b = fresh_node("ui-lost", database_url=a.database())
    ui = ui_for(a).goto("#/cluster")
    expect(ui.t("node-card-ui-lost-health")).to_have_text("healthy")
    killed = time.time()
    b.kill()
    expect(ui.t("node-card-ui-lost-health")).to_have_text("missing", timeout=45_000)
    assert time.time() - killed <= 30, "shown as missing after %.0f s" % (time.time() - killed)
    expect(ui.t("node-card-ui-live-health")).to_have_text("healthy")
    assert a.get("/api/healthz").status == 200


@pytest.mark.story("neocloud", "029", ac=3)
@pytest.mark.story("neocloud", "014", ac=5)
def test_a_node_whose_lua_cpath_names_a_library_lists_no_native_module(ui_for, fresh_node, native_lib):
    """The Cluster screen lists each node's native modules: none, on a node whose `LUA_CPATH` names a library too (a node
    no longer installs native modules from its `LUA_CPATH`, decision 040), so no node is flagged as missing one."""
    has = fresh_node("ui-native", native_modules=native_lib)
    fresh_node("ui-plain", database_url=has.database())
    ui = ui_for(has).goto("#/cluster")
    expect(ui.t("node-card-ui-native")).to_be_visible()
    expect(ui.t("node-card-ui-plain")).to_be_visible()
    expect(ui.page.locator('[data-testid^="node-card-ui-native-native-"]')).to_have_count(0)
    expect(ui.page.locator('[data-testid^="node-card-ui-plain-native-"]')).to_have_count(0)

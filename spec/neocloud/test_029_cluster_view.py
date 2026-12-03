"""Story 029: See the cluster (the data behind the Cluster screen)."""
import pytest

from neocloud.helpers import HTTP, echo_app, until

STORY = "029"


@pytest.mark.story("neocloud", STORY, ac=1)
def test_each_node_has_a_last_heartbeat_loaded_apps_and_native_modules(node, node_b):
    """The Cluster screen lists each node with its last heartbeat, loaded apps and native modules (each loaded app shows
    its VMs, memory, idle time and where it loaded from)."""
    app = node.unique("shown")
    node.deploy(app, {"main.luau": echo_app("x")}, apis=HTTP)
    assert node.app(app).status == 200
    def mine():
        nodes = {n["name"]: n for n in node.get("/api/cluster").data["nodes"]}
        return nodes if app in nodes.get("spec-a", {}).get("loaded", {}) else None
    nodes = until(mine, 15, 0.5)
    assert nodes, "the loaded app never showed in the cluster view"
    me = nodes["spec-a"]
    assert me["healthy"] is True and 0 <= me["heartbeat_age_secs"] < 15 and me["native"] == []
    loaded = me["loaded"][app]
    assert loaded["revision"] == node.get("/api/apps").data["apps"][app]
    assert {"vms", "memory_bytes", "idle_secs", "load_ms", "loaded_from", "revision"} <= set(loaded), loaded
    assert loaded["vms"] >= 1 and loaded["loaded_from"] in ("store", "cache", "bundle cache") or loaded["loaded_from"]
    assert "spec-b" in nodes and nodes["spec-b"]["healthy"] is True


@pytest.mark.story("neocloud", STORY, ac=2)
def test_the_limits_and_the_active_adapters_are_shown(node, limits_node):
    """Limits (call time, memory, VMs per app, idle time) and the active adapters are shown."""
    p = node.get("/api/platform").data
    assert p["limits"] == {"call_budget_ms": 10000, "vm_memory_mb": 64, "pool_size": 2, "idle_evict_secs": 120, "bundle_bytes": 8 * 1024 * 1024}
    assert {"kv", "sql", "cache", "queue", "secrets", "bundles", "telemetry"} <= set(p["adapters"])
    q = limits_node.get("/api/platform").data["limits"]
    assert (q["call_budget_ms"], q["vm_memory_mb"], q["pool_size"], q["idle_evict_secs"]) == (1000, 16, 1, 4)
    assert limits_node.get("/api/cluster").data["served_by"] == "spec-limits"

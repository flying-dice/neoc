"""Story 014: Install native modules on a node."""
import pytest

from harness import native as native_mod
from neocloud.helpers import HTTP, Node, echo_app, json_app, make_zip, routed, same, until

STORY = "014"
NATTY = routed('if req.path == "/" then local h = require("hello_native") return h.greet("world") .. " " .. tostring(h.add(40, 2)) end',
               'local _ = 0')


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_library_matching_lua_cpath_is_offered_and_a_broken_one_is_logged_and_left_out(native_node):
    """A library whose file name matches a template in the node's `LUA_CPATH` is offered as a native module after the
    node starts; one that fails to open or has the wrong ABI is logged and left out."""
    assert native_node.get("/api/platform").data["modules"]["native"] == ["hello_native"]
    assert "broken" in native_node.log and "native module skipped" in native_node.log


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_library_with_a_stale_abi_is_logged_and_left_out(neocloud_bin, scratch, tmp_path_factory):
    """...one that has the wrong ABI is logged and left out."""
    if not native_mod.SUPPORTED:
        pytest.skip("native modules are Linux and macOS only")
    root = tmp_path_factory.mktemp("stale")
    libs = native_mod.NativeLibs(root)
    libs.build("stale", "stale-abi")
    d = root / "modules"
    d.mkdir()
    import shutil
    shutil.copy(str(libs.stale), str(d / ("hello_native." + native_mod.EXT)))
    n = Node(neocloud_bin, scratch, "spec-stale", env={"LUA_CPATH": str(d / ("?." + native_mod.EXT))})
    try:
        n.start()
        assert n.get("/api/platform").data["modules"]["native"] == []
        assert "native module skipped" in n.log and "hello_native" in n.log, n.log[-800:]
    finally:
        n.stop()


@pytest.mark.story("neocloud", "014", ac=2)
def test_with_lua_cpath_unset_the_node_has_no_native_modules(node):
    """With `LUA_CPATH` unset the node has no native modules."""
    assert node.get("/api/platform").data["modules"]["native"] == []
    assert all(n["native"] == [] for n in node.get("/api/cluster").data["nodes"] if n["name"] == "spec-a")


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_native_module_is_declared_and_granted_like_any_other(native_node):
    """A native module is granted and declared like any other module; an app without the grant cannot load it by any
    path."""
    app = native_node.unique("natty")
    r = native_node.post("/api/apps/%s/deployments" % app, {"files": {"main.luau": NATTY}, "apis": HTTP + ["hello_native"], "grant": HTTP})
    assert r.status == 201 and r.data["pending"] == ["hello_native"]
    assert native_node.app(app).status >= 500, "not usable while pending"
    assert native_node.post("/api/apps/%s/grants/hello_native?by=cli" % app).status == 200
    assert native_node.wait_app(app, lambda r: r.text == "hello, world 42")
    assert native_node.delete("/api/apps/%s/grants/hello_native" % app).status == 200
    assert until(lambda: native_node.app(app).status >= 500, 10)
    # a grant for a library this node does not have is refused
    bad = native_node.post("/api/apps/%s/grants/not_installed" % app)
    assert bad.status == 400 and "isn't installed" in bad.error


@pytest.mark.story("neocloud", STORY, ac=3)
def test_an_app_cannot_reach_a_native_module_by_reassigning_cpath_or_loadlib(native_node, native_lib):
    """...an app without the grant cannot load it by any path (`package.cpath`, `package.loadlib`)."""
    ext = native_mod.EXT
    code = json_app('tostring(by_cpath) .. ": " .. tostring(why_cpath) .. " | " .. tostring(loaded) .. ": " .. tostring(why_loadlib)',
                  'package.cpath = %r\nlocal by_cpath, why_cpath = pcall(require, "hello_native")\n'
                  'local loaded, why_loadlib = package.loadlib(%r, "luaopen_hello_native")'
                  % (str(native_lib / ("?." + ext)), str(native_lib / ("hello_native." + ext))))
    app = native_node.unique("sneak")
    assert native_node.deploy(app, {"main.luau": code}, apis=HTTP).status == 201
    got = native_node.wait_app(app, lambda r: r.status == 200 and r.text.startswith("false"))
    assert got is not None, native_node.app(app)
    assert got.text.count("isn't granted to %s" % app) == 2, got.text


@pytest.mark.story("neocloud", "014", ac=4)
def test_a_native_library_inside_an_app_package_is_refused(native_node, native_lib):
    """A native library inside an app package is refused."""
    blob = (native_lib / ("hello_native." + native_mod.EXT)).read_bytes()
    r = native_node.deploy_package(native_node.unique("carry"), make_zip({"main.luau": echo_app(), "native/hello_native." + native_mod.EXT: blob}),
                                   "application/zip", query="")
    assert r.status == 400 and "installed by the node operator" in r.error, r


@pytest.mark.story("neocloud", "014", ac=5)
@pytest.mark.story("neocloud", "029", ac=3)
def test_the_cluster_lists_each_nodes_native_modules_so_a_missing_one_can_be_flagged(fresh_node, native_node):
    """The Cluster screen lists each node's native modules and flags a node missing one that others have (the view says
    which node has which, and a node without it shows an empty list)."""
    plain = fresh_node("spec-plain", database_url=native_node.database())
    def listing():
        return {n["name"]: n["native"] for n in native_node.get("/api/cluster").data["nodes"]}
    assert until(lambda: listing().get("spec-plain") == [] and listing().get("spec-native") == ["hello_native"], 20, 0.5), listing()

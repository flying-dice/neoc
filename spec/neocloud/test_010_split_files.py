"""Story 010: Split an app across files."""
import pytest

from neocloud.helpers import HTTP, Node, echo_app, manifest, routed, until

STORY = "010"

MAIN = routed('''
  if req.path == "/slug" then return require("lib.slug").make("A B") end
  if req.path == "/pkg" then return require("pkg") end
  if req.path == "/once" then
    require("util"); require("util")
    return tostring(LOADS)
  end
  if req.path == "/cycle" then local ok, err = pcall(require, "ca") return tostring(err) end
  if req.path == "/path" then return package.path end
  if req.path == "/extra" then return require("elsewhere") end
  if req.path == "/changed" then
    package.path = package.path .. ";other/?.luau"
    return require("moved")
  end
  if req.path == "/nested" then return require("sub.a") end
  if req.path == "/ungranted" then
    local ok, err = pcall(require, "needs_kv")
    return tostring(ok) .. ":" .. tostring(err)
  end
  if req.path == "/util" then return require("util").name end''', 'local _ = 0')

FILES = {
    "main.luau": MAIN,
    "util.luau": 'LOADS = (LOADS or 0) + 1\nreturn { name = "util" }',
    "lib/slug.luau": 'return { make = function(s) return string.lower((string.gsub(s, " ", "-"))) end }',
    "pkg/init.luau": 'return "pkg-init"',
    "ca.luau": 'return require("cb")',
    "cb.luau": 'return require("ca")',
    "extra/elsewhere.luau": 'return "extra-found"',
    "other/moved.luau": 'return "moved-found"',
    "sub/a.luau": 'return require("sub.b")',
    "sub/b.luau": 'return "sub-b"',
    "needs_kv.luau": 'return require("neocloud:kv")',
}


@pytest.fixture(scope="module")
def app(limits_node):
    # limits_node has one VM per app, so "once per VM" is observable as "once"
    name = limits_node.unique("split")
    r = limits_node.deploy(name, FILES, apis=HTTP)
    assert r.status == 201, r
    return limits_node, name


@pytest.mark.story("neocloud", STORY, ac=1)
def test_require_finds_a_neighbour_file_a_dotted_path_and_a_folder_module(app):
    """`require("util")` finds `util.luau` at the app root, with no setting; a folder with `init.luau` is a module (and
    `require("lib.slug")` is `lib/slug.luau`)."""
    n, a = app
    assert n.app(a, "/util").data == "util"
    assert n.app(a, "/slug").data == "a-b"
    assert n.app(a, "/pkg").data == "pkg-init"


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_nested_file_reaches_its_neighbour_by_its_path_from_the_app_root(app):
    """A file in a folder is its dotted path from the root: `sub/a.luau` reaches `sub/b.luau` as `require("sub.b")`."""
    n, a = app
    assert n.app(a, "/nested").data == "sub-b"
    assert n.app(a, "/util").data == "util"  # and a root file is found from the root


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_module_runs_once_per_vm(app):
    """A module runs once per VM however often it is required."""
    n, a = app
    assert n.app(a, "/once").text == "1"
    assert n.app(a, "/once").text == "1"


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_require_cycle_fails_with_an_error_naming_the_files(app):
    """...a require cycle fails with an error naming the files."""
    n, a = app
    text = n.app(a, "/cycle").text
    assert "loop" in text and "ca" in text and "cb" in text, text


@pytest.mark.story("neocloud", STORY, ac=3)
def test_an_app_can_change_package_path(app):
    """An app can change `package.path`."""
    n, a = app
    assert n.app(a, "/changed").data == "moved-found"


@pytest.mark.story("neocloud", STORY, ac=3)
def test_an_operators_lua_path_sets_the_starting_value(fresh_node):
    """...and an operator's `LUA_PATH` sets the starting value."""
    n = fresh_node("spec-luapath", env={"LUA_PATH": "extra/?.luau;;"})
    n.deploy("lp", {"main.luau": MAIN, "extra/elsewhere.luau": 'return "extra-found"'}, apis=HTTP)
    assert n.app("lp", "/path").data.startswith("extra/?.luau;")
    assert n.app("lp", "/extra").data == "extra-found"


@pytest.mark.story("neocloud", STORY, ac=4)
def test_no_special_folder_and_no_manifest_key_is_needed_or_offered(app, node):
    """No special folder and no manifest key is needed or offered for modules: modules in any folder load, and a
    `modules`/`paths` key in the manifest changes nothing."""
    n, a = app
    b = node.unique("nokey")
    files = {"main.luau": routed('if req.path == "/" then return require("anywhere.deep.mod") end', 'local _ = 0'),
             "anywhere/deep/mod.luau": 'return "deep"',
             "neocloud.json": manifest(apis=HTTP, modules=["lib"], paths=["lib/?.luau"], package={"path": "lib/?.luau"})}
    assert node.post("/api/apps/%s/deployments" % b, {"files": {k: v for k, v in files.items() if k != "neocloud.json"},
                                                      "apis": HTTP, "grant_declared": True}).status == 201
    assert node.wait_app(b, lambda r: r.status == 200).data == "deep"


@pytest.mark.story("neocloud", STORY, ac=5)
def test_files_need_no_grant_but_can_use_only_granted_modules(app):
    """Files need no grant: they can use only the modules the app was granted."""
    n, a = app
    assert n.app(a, "/util").data == "util", "a sibling file needs no grant"
    got = n.app(a, "/ungranted").data
    assert got.startswith("false:") and "neocloud:kv isn't granted to %s" % a in got, got

"""Story 009: Control where modules are found, the Lua way."""
import json

import pytest

from harness.runner import flat

STORY = ("neoc", "009")

DEFAULT_PATH = "./?.luau;./?.lua;./?/init.luau;./?/init.lua"
DEFAULT_CPATH = "./?.so;./?.dylib"
SHOW = 'print(package.path)\nprint(package.cpath)'


def norm(paths):
    """Lua 5.1 leaves the ';' that was beside ';;' (`a;;` gives `a;<default>;`): compare without stray separators."""
    return paths.strip(";")


def show(sandbox, env=None):
    res = sandbox.script(SHOW, env=env)
    assert res.returncode == 0, res
    path, cpath = res.stdout.splitlines()
    return path, cpath


@pytest.mark.story(*STORY, ac=1)
def test_package_path_starts_as_lua_path_with_double_semicolon_for_the_default_and_empty_is_empty(sandbox):
    """`package.path` starts as the value of `LUA_PATH`, and a `;;` in it stands for the default path. An empty `LUA_PATH` is an empty path."""
    assert show(sandbox, {"LUA_PATH": "./mine/?.luau"})[0] == "./mine/?.luau"
    assert norm(show(sandbox, {"LUA_PATH": "./mine/?.luau;;"})[0]) == "./mine/?.luau;" + DEFAULT_PATH
    assert norm(show(sandbox, {"LUA_PATH": ";;./last/?.luau"})[0]) == DEFAULT_PATH + ";./last/?.luau"
    assert show(sandbox, {"LUA_PATH": ""})[0] == ""


@pytest.mark.story(*STORY, ac=2)
def test_package_cpath_starts_as_lua_cpath_with_double_semicolon_for_the_default(sandbox):
    """`package.cpath` starts as the value of `LUA_CPATH`, with `;;` standing for the default `./?.so;./?.dylib` (`./?.dll` where there is no Unix)."""
    assert show(sandbox, {"LUA_CPATH": "./native/?.so"})[1] == "./native/?.so"
    cpath = norm(show(sandbox, {"LUA_CPATH": "./native/?.so;;"})[1])
    assert cpath == "./native/?.so;" + DEFAULT_CPATH


@pytest.mark.story(*STORY, ac=3)
def test_with_neither_variable_set_the_defaults_apply(sandbox):
    """With neither variable set, `package.path` is `./?.luau;./?.lua;./?/init.luau;./?/init.lua`."""
    path, cpath = show(sandbox)
    assert path == DEFAULT_PATH
    assert cpath == DEFAULT_CPATH  # the vault's default on Linux and macOS


@pytest.mark.story(*STORY, ac=4)
def test_assigning_package_path_changes_where_the_next_require_looks(sandbox):
    """A script that assigns `package.path` or `package.cpath` changes where the next `require` looks."""
    sandbox.write("elsewhere/m.luau", 'return "from elsewhere"')
    res = sandbox.script('print((pcall(require, "m")))\npackage.path = "./elsewhere/?.luau"\nprint(require("m"))\n'
                         'package.cpath = "./nowhere/?.so"\nprint(select(2, pcall(require, "z")))')
    lines = res.stdout.splitlines()
    assert lines[0] == "false" and lines[1] == "from elsewhere", res
    assert "no file './nowhere/z.so'" in res.stdout and "no file './z.so'" not in res.stdout


@pytest.mark.story(*STORY, ac=5)
def test_lua_path_can_point_at_a_sibling_folder_and_still_find_the_scripts_neighbours(sandbox):
    """`LUA_PATH="../text_utils/?.luau;;" neoc run main.luau` loads `text_utils` from the sibling folder and still finds the script's neighbours."""
    sandbox.write("text_utils/text_utils.luau", 'return { shout = function(s) return s:upper() .. "!" end }')
    sandbox.write("app/helper.luau", 'return "neighbour"')
    sandbox.write("app/main.luau", 'print(require("text_utils").shout("hi"), require("helper"))')
    res = sandbox.run("main.luau", cwd=sandbox.work / "app", env={"LUA_PATH": "../text_utils/?.luau;;"})
    assert res.returncode == 0 and res.stdout.strip() == "HI!\tneighbour", res


@pytest.mark.story(*STORY, ac=6)
def test_package_loaded_preload_loaders_loadlib_and_seeall_behave_as_in_lua_51(sandbox):
    """`package.loaded`, `package.preload`, `package.loaders` (four loaders: preload, Lua, C, all-in-one), `package.loadlib` and `package.seeall` exist and behave as in the Lua 5.1 manual §5.3."""
    res = sandbox.script(r'''
print(type(package.loaded), type(package.preload), type(package.loaders), type(package.loadlib), type(package.seeall))
print(#package.loaders)
for i, l in ipairs(package.loaders) do assert(type(l) == "function", i) end
-- preload: a function is the loader, called with the name; its value is stored in package.loaded
package.preload["made_up"] = function(name) return { name = name } end
print(require("made_up").name, package.loaded.made_up == require("made_up"))
-- the first loader is the preload loader: it answers a loader function for a preload entry, else an explanation
print(type(package.loaders[1]("made_up")), type(package.loaders[1]("absent_name")))
-- a loader inserted first is asked first
table.insert(package.loaders, 1, function(name) if name == "via_custom" then return function() return "custom!" end end end)
print(require("via_custom"))
-- seeall
local m = {}
package.seeall(m)
print(getmetatable(m).__index == _G)
-- loadlib on a missing file: nil, message, "open"
local f, msg, where = package.loadlib("./no_such_library.so", "*")
print(f, type(msg), where)
-- a value already in package.loaded is returned without any loader running
package.loaded.preset = "preset value"
print(require("preset"))
''', "-A")
    assert res.returncode == 0, res
    lines = res.stdout.splitlines()
    assert lines[0] == "table\ttable\ttable\tfunction\tfunction"
    assert lines[1] == "4"
    assert lines[2] == "made_up\ttrue"
    assert lines[3] == "function\tstring"
    assert lines[4] == "custom!"
    assert lines[5] == "true"
    assert lines[6].startswith("nil\tstring\topen")
    assert lines[7] == "preset value"


@pytest.mark.story(*STORY, ac=7)
def test_neoc_json_and_neoc_environment_variables_do_not_change_search_paths(sandbox):
    """`neoc.json` has no key that changes search paths, and there is no neoc-specific environment variable for them."""
    sandbox.write("neoc.json", json.dumps({"allow": [], "path": "./x/?.luau", "cpath": "./x/?.so", "package_path": "./x/?.luau",
                                           "package": {"path": "./x/?.luau"}, "luaPath": "./x/?.luau"}))
    env = {"NEOC_PATH": "./x/?.luau", "NEOC_LUA_PATH": "./x/?.luau", "NEOC_CPATH": "./x/?.so", "NEOC_LUA_CPATH": "./x/?.so",
           "NEOC_PACKAGE_PATH": "./x/?.luau", "NEOC_MODULE_PATH": "./x/?.luau"}
    assert show(sandbox, env) == (DEFAULT_PATH, DEFAULT_CPATH)


@pytest.mark.story(*STORY, ac=8)
@pytest.mark.native
@pytest.mark.parametrize("kind", ["zip", "dir"])
def test_in_a_package_the_extraction_folder_comes_first_on_package_cpath(sandbox, native_libs, kind):
    """In a package or a compiled executable, the folder where its native libraries were extracted comes first on `package.cpath`, before `LUA_CPATH`."""
    ext = native_libs.filename.rsplit(".", 1)[1]
    files = {"main.luau": SHOW, "hello_native." + ext: native_libs.good.read_bytes()}
    if kind == "zip":
        target = sandbox.make_zip("pkg.zip", files)
    else:
        for name, data in files.items():
            sandbox.write("pkg/" + name, data)
        target = "pkg"
    res = sandbox.run(target, env={"LUA_CPATH": "./mine/?.so"})
    assert res.returncode == 0, res
    cpath = res.stdout.splitlines()[1]
    first, _, rest = cpath.partition(";")
    assert str(sandbox.cache_dir / "native") in first, cpath
    assert rest.startswith("./mine/?.so") or "./mine/?.so" in rest, cpath
    assert cpath.index(str(sandbox.cache_dir)) < cpath.index("./mine/?.so")

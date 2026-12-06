"""Story 018: Use the built-in modules for common needs (and the catalogue of design 006)."""
import re

import pytest

from harness.traceability import vault

STORY = ("neoc", "018")


def catalogue():
    """Module names from the vault's catalogue design: {namespace: [name, ...]}."""
    text = (vault("neoc") / "designs" / "006-built-in-module-catalogue.md").read_text(encoding="utf-8")
    names = {}
    for ns in ("std", "lib"):
        section = re.search(r"^### `%s:`\n(.*?)(?=^### |\Z)" % ns, text, re.M | re.S).group(1)
        names[ns] = re.findall(r"^\| `(%s:[a-z0-9_]+)` \|" % ns, section, re.M)
    return names


CATALOGUE = catalogue()
ALL = [n for names in CATALOGUE.values() for n in names]

LOAD_ALL = '''
local failed = {}
for _, name in ipairs({%s}) do
  local ok, err = pcall(require, name)
  if not ok then failed[#failed + 1] = name .. ": " .. string.sub(tostring(err), 1, 120) end
end
print("failed:" .. #failed)
for _, f in ipairs(failed) do print(f) end
'''


def lua_list(names):
    return ", ".join('"%s"' % n for n in names)


@pytest.mark.story(*STORY, ac=1)
def test_the_catalogue_lists_forty_four_modules_in_two_namespaces(sandbox):
    """Built-in modules are required by name in two namespaces: `std:` (for example `std:fs`) and `lib:` (for example `lib:http`, `lib:json`, `lib:unicode`, `lib:test`); the catalogue lists all 44."""
    assert {k: len(v) for k, v in CATALOGUE.items()} == {"std": 11, "lib": 33}
    assert len(ALL) == 44
    for example in ("std:fs", "lib:http", "lib:json", "lib:unicode", "lib:test"):
        assert example in ALL
    # no third namespace: a `vnd:` name is an unknown module like any other
    res = sandbox.script('require("vnd:toml")', "--allow", "vnd:toml")
    assert res.returncode != 0, res


@pytest.mark.story(*STORY, ac=2)
def test_a_builtin_module_is_a_package_preload_entry_and_follows_the_permission_rules(sandbox):
    """A built-in module is an entry of `package.preload`, so it follows the same loading and permission rules as any other module."""
    res = sandbox.script('local n = 0\nfor _, name in ipairs({%s}) do\n  assert(type(package.preload[name]) == "function", name)\n  n = n + 1\nend\n'
                         'print(n)\nprint((pcall(require, "lib:json")))' % lua_list(ALL))
    assert res.returncode == 0 and res.stdout.split() == ["44", "false"], res  # present, and not loadable unallowed


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.parametrize("namespace", ["std", "lib"])
def test_every_module_of_the_catalogue_is_present_and_requirable_with_allow(sandbox, namespace):
    """Every module of the catalogue is present in the released binary."""
    names = CATALOGUE[namespace]
    res = sandbox.script(LOAD_ALL % lua_list(names), "--allow", ",".join(names))
    assert res.returncode == 0 and res.stdout.splitlines()[0] == "failed:0", res


@pytest.mark.story(*STORY, ac=4)
def test_a_builtin_module_needs_nothing_installed_beyond_neoc(sandbox):
    """A built-in module needs nothing installed on the machine beyond neoc (a module that talks to a service, such as `lib:http` to a server, needs that service)."""
    res = sandbox.script(LOAD_ALL % lua_list(ALL), "--allow", ",".join(ALL), env={"PATH": "/usr/bin:/bin", "DOCKER_HOST": None})
    assert res.returncode == 0 and res.stdout.splitlines()[0] == "failed:0", res  # loading needs no service; only use does


@pytest.mark.story(*STORY, ac=5)
def test_a_builtin_that_does_not_exist_lists_the_closest_names(sandbox):
    """A built-in module that does not exist is an error that lists the closest names."""
    for wrong, near in (("lib:jsn", "lib:json"), ("std:fz", "std:fs"), ("lib:regx", "lib:regex")):
        res = sandbox.script('require("%s")' % wrong)
        assert res.returncode == 1 and 'did you mean "%s"' % near in res.flat_stderr, res

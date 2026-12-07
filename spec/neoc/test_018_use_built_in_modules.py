"""Story 018: Use the built-in modules for common needs (and the catalogue of design 006)."""
import re

import pytest

from harness.traceability import vault

STORY = ("neoc", "018")


def catalogue():
    """Module names from the vault's catalogue design, by the group each had before `@neoc/*`: {"std": [...], "lib": [...]}."""
    text = (vault("neoc") / "designs" / "006-built-in-module-catalogue.md").read_text(encoding="utf-8")
    names = {}
    for group in ("std", "lib"):
        section = re.search(r"^### [^\n]*\(formerly `%s:`\)\n(.*?)(?=^### |\Z)" % group, text, re.M | re.S).group(1)
        names[group] = re.findall(r"^\| `(@neoc/[a-z0-9_]+)` \|", section, re.M)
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
def test_the_catalogue_lists_forty_four_modules_under_neoc(sandbox):
    """Built-in modules are required as `@neoc/<name>` (for example `@neoc/fs`, `@neoc/http`, `@neoc/json`, `@neoc/unicode`, `@neoc/test`), beside Lute's `@std/*`; the catalogue lists all 44."""
    assert {k: len(v) for k, v in CATALOGUE.items()} == {"std": 11, "lib": 33}
    assert len(ALL) == 44 and len(set(ALL)) == 44
    for example in ("@neoc/fs", "@neoc/http", "@neoc/json", "@neoc/unicode", "@neoc/test"):
        assert example in ALL
    # beside Lute's own library, which needs no grant
    res = sandbox.script('print(type(require("@neoc/json")), type(require("@std/json").serialize))', "--allow", "@neoc/json")
    assert res.returncode == 0 and res.stdout.split() == ["table", "function"], res
    # no other scope or namespace: a `vnd:` name is an unknown module like any other
    res = sandbox.script('require("vnd:toml")', "--allow", "vnd:toml")
    assert res.returncode != 0, res


@pytest.mark.story(*STORY, ac=2)
def test_neoc_is_a_reserved_mount_a_project_alias_cannot_shadow(sandbox):
    """`@neoc` is a reserved mount of Luau's require-by-string, as `@std`, `@batteries` and `@lute` are: a project's own `neoc` alias (`.luaurc`, `.config.luau`) never shadows it, and a module required twice is the same table."""
    sandbox.write(".luaurc", '{ "aliases": { "neoc": "./mine" } }')
    sandbox.write("mine/json.luau", 'return "mine"')
    res = sandbox.script('local j = require("@neoc/json")\nprint(type(j), j == require("@neoc/json"), j == require("@NEOC/json"))',
                         "--allow", "@neoc/json")
    assert res.returncode == 0 and res.stdout.split() == ["table", "true", "true"], res


@pytest.mark.story(*STORY, ac=3)
def test_a_builtin_module_is_granted_by_its_neoc_name(sandbox):
    """A built-in module follows the same permission rules as any other module: it is granted by its `@neoc/` name (`--allow @neoc/fs`, `NEOC_ALLOW`, `neoc.json`), asked about as it is about to load, and refused when it is not granted."""
    probe = 'print((pcall(require, "@neoc/json")))'
    refused = sandbox.script(probe, "--no-prompt")
    assert refused.returncode == 0 and refused.stdout.split() == ["false"], refused
    assert sandbox.script(probe, "--allow", "@neoc/json").stdout.split() == ["true"]
    assert sandbox.script(probe, env={"NEOC_ALLOW": "@neoc/json"}).stdout.split() == ["true"]
    sandbox.write("neoc.json", '{ "allow": ["@neoc/json"] }')
    assert sandbox.script(probe).stdout.split() == ["true"]
    # the refusal names the module as it is granted
    res = sandbox.script('require("@neoc/fs")', "--no-prompt")
    assert res.returncode == 1 and 'permission denied for module "@neoc/fs"' in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=4)
def test_a_former_name_is_gone_and_says_the_new_one(sandbox):
    """The former names (`std:fs`, `lib:json`) are gone, with no alias: requiring one is an error that says the new name (`std:fs is now @neoc/fs`)."""
    for old, new in (("std:fs", "@neoc/fs"), ("lib:json", "@neoc/json")):
        res = sandbox.script('require("%s")' % old, "--allow", new)
        assert res.returncode == 1 and "%s is now %s" % (old, new) in res.flat_stderr, res
        # granting the old name grants nothing, and says the new one
        res = sandbox.script('print(1)', "--allow", old)
        assert res.returncode == 1 and "%s is now %s" % (old, new) in res.flat_stderr, res


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.parametrize("group", ["std", "lib"])
def test_every_module_of_the_catalogue_is_present_and_requirable_with_allow(sandbox, group):
    """Every module of the catalogue is present in the released binary."""
    names = CATALOGUE[group]
    res = sandbox.script(LOAD_ALL % lua_list(names), "--allow", ",".join(names))
    assert res.returncode == 0 and res.stdout.splitlines()[0] == "failed:0", res


@pytest.mark.story(*STORY, ac=6)
def test_a_builtin_module_needs_nothing_installed_beyond_neoc(sandbox):
    """A built-in module needs nothing installed on the machine beyond neoc (a module that talks to a service, such as `@neoc/http` to a server, needs that service)."""
    res = sandbox.script(LOAD_ALL % lua_list(ALL), "--allow", ",".join(ALL), env={"PATH": "/usr/bin:/bin", "DOCKER_HOST": None})
    assert res.returncode == 0 and res.stdout.splitlines()[0] == "failed:0", res  # loading needs no service; only use does


@pytest.mark.story(*STORY, ac=7)
def test_a_builtin_that_does_not_exist_lists_the_closest_names(sandbox):
    """A built-in module that does not exist is an error that lists the closest names."""
    for wrong, near in (("@neoc/jsn", "@neoc/json"), ("@neoc/fz", "@neoc/fs"), ("@neoc/regx", "@neoc/regex")):
        res = sandbox.script('require("%s")' % wrong)
        assert res.returncode == 1 and 'did you mean "%s"' % near in res.flat_stderr, res
        assert "neoc::E0001" in res.stderr, res

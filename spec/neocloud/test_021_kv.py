"""Story 021: Store values by key."""
import time

import pytest

from neocloud.helpers import HTTP, routed, until

STORY = "021"
KV = HTTP + ["neocloud:kv", "lib:json"]

CODE = routed('''
  local key = req.path:match("^/get/(.+)$")
  if key then local v = kv.get(key) if v == nil then return http.response(404, "none") end return v end
  key = req.path:match("^/put/(.+)$")
  if key then kv.put(key, req:json()) return "ok" end
  key = req.path:match("^/ttl/(.+)$")
  if key then kv.put(key, "short", { ttl = 1.5 }) return "ok" end
  local prefix, limit = req.path:match("^/list/([^/]*)/?(%d*)$")
  if prefix then
    if limit ~= "" then return kv.list({ prefix = prefix, limit = tonumber(limit) }) end
    return kv.list({ prefix = prefix })
  end
  if req.path == "/kind" then
    local v = kv.get("doc")
    local out = json.object()
    out:set("kind", type(v))
    out:set("is_table", type(v) == "table")
    return out
  end''', 'local kv = require("neocloud:kv")\nlocal json = require("lib:json")')


@pytest.fixture(scope="module")
def app(node):
    name = node.unique("kv")
    assert node.deploy(name, {"main.luau": CODE}, apis=KV).status == 201
    return name


@pytest.mark.story("neocloud", STORY, ac=1)
def test_a_value_put_on_one_node_is_read_on_another_straight_away(node, node_b, app):
    """A value put on one node is read on another straight away."""
    assert node.app(app, "/put/shared", method="POST", json_body={"n": 1}).text == "ok"
    got = node_b.app(app, "/get/shared")
    assert got.status == 200 and got.data == {"n": 1}, got
    assert got.headers["x-neocloud-node"] == "spec-b"
    node_b.app(app, "/put/shared", method="POST", json_body={"n": 2})
    assert node.app(app, "/get/shared").data == {"n": 2}


@pytest.mark.story("neocloud", STORY, ac=2)
def test_a_value_with_a_ttl_is_gone_after_it_expires(node, app):
    """A value with a TTL is gone after it expires."""
    node.app(app, "/ttl/short-lived")
    assert node.app(app, "/get/short-lived").status == 200
    assert until(lambda: node.app(app, "/get/short-lived").status == 404, 10, 0.25), "never expired"
    assert node.get("/api/apps/%s/kv" % app, params={"prefix": "short-"}).data["entries"] == []


@pytest.mark.story("neocloud", STORY, ac=3)
def test_list_returns_keys_by_prefix_with_a_limit(node):
    """`list` returns keys by prefix with a limit (100 by default, 1,000 at the most, in key order)."""
    name = node.unique("kvlist")
    node.deploy(name, {"main.luau": CODE.replace("kv.put(key, req:json())", "for i = 1, 1200 do kv.put(key .. string.format('%04d', i), i) end")}, apis=KV)
    node.app(name, "/put/n-", method="POST", json_body={})
    node.app(name, "/put/other-", method="POST", json_body={})
    default = node.app(name, "/list/n-").data
    assert len(default) == 100 and default[0]["key"] == "n-0001" and default[99]["key"] == "n-0100"
    assert [e["key"] for e in default] == sorted(e["key"] for e in default)
    assert len(node.app(name, "/list/n-/7").data) == 7
    assert len(node.app(name, "/list/n-/5000").data) == 1000
    assert all(e["key"].startswith("other-") for e in node.app(name, "/list/other-/3").data)
    api = node.get("/api/apps/%s/kv" % name, params={"prefix": "n-"}).data["entries"]
    assert len(api) == 1000


@pytest.mark.story("neocloud", STORY, ac=4)
def test_values_reach_the_script_as_handles_not_tables(node, app):
    """Values reach the script as handles on one document, not copied into tables."""
    node.app(app, "/put/doc", method="POST", json_body={"a": [1, 2, 3]})
    r = node.app(app, "/kind")
    assert r.data["is_table"] is False and r.data["kind"] != "table", r.data
    assert node.app(app, "/get/doc").data == {"a": [1, 2, 3]}

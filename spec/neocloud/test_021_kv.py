"""Story 021: Store values by key. Criteria 2, 3 and 4 are specified in crates/neocloud/features/021-*.feature; criterion 1
needs a second node."""

import pytest

from neocloud.helpers import HTTP, routed

STORY = "021"
KV = HTTP + ["neocloud:kv", "@neoc/json"]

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
  end''', 'local kv = require("neocloud:kv")\nlocal json = require("@neoc/json")')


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

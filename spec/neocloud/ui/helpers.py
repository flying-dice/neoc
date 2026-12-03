"""Seeding for the GUI tests: apps and state made through the control API (the tests then look at them in the console)."""
from __future__ import annotations

from typing import Any, Dict, List, Optional

from neocloud.helpers import HTTP, Node, echo_app

STATE_APP = '''local http = require("neocloud:http")
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local queue = require("neocloud:queue")
http.on_request(function(req)
  if req.path == "/kv" then kv.put("greeting", { text = "hello kv" }); kv.put("other:one", 1); return "stored" end
  if req.path == "/sql" then
    sql.exec("CREATE TABLE IF NOT EXISTS notes (id int, body text)")
    sql.exec("DELETE FROM notes")
    sql.exec("INSERT INTO notes VALUES (1, 'first note')")
    return "created"
  end
  if req.path == "/print" then print("console-line-" .. (req:text() or "")) return "printed" end
  if req.path == "/warn" then error("handler exploded on purpose") end
  return "ok"
end)
queue.on_message("jobs", function(message) error("cannot process") end)
'''
STATE_APIS = HTTP + ["neocloud:kv", "neocloud:sql", "neocloud:queue"]


def deploy(node: Node, app: str, files: Optional[Dict[str, str]] = None, apis: Optional[List[str]] = None,
           grant: bool = True, **extra: Any) -> str:
    """Deploy and return the new revision id (the API answers 201)."""
    r = node.deploy(app, files if files is not None else {"main.luau": echo_app("hi")}, apis=apis, grant=grant, **extra)
    assert r.status in (200, 201), r
    return r.data["revision"]


def state_app(node: Node, prefix: str = "state", **extra: Any) -> str:
    """A live app with KV, SQL and a queue whose handler always fails (so messages are dead-lettered after `max_retries`)."""
    app = node.unique(prefix)
    deploy(node, app, {"main.luau": STATE_APP}, apis=STATE_APIS, queues={"jobs": {"max_retries": 1}}, label="state", **extra)
    return app

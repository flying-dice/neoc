--!strict
-- @neoc/websocket as a script sees it: its answers (websocket.json), then what it asserts.
-- These are the module's refusals before anything is sent; a socket's messages, its close and a refused upgrade (a
-- `status` error) are the crate's own tests (`crates/neoc-vm-lib/websocket/src/tests.rs`). Nothing reaches the
-- network: the address is a loopback listener that is never answered, and every call here is refused before it
-- connects.
local websocket = require("@neoc/websocket")
local net = require("@neoc/net")
local out = {}

local listener = assert(net.TcpListener.bind("127.0.0.1:0"))
local base = "ws://" .. assert(listener:addr())

-- a failure is `(nil, err)` with a kind, and what the kind carries
local function kind(url: string, opts: neoc_websocket_ConnectOptions?): string
  local ws, err = websocket.connect(url, opts)
  assert(ws == nil and err ~= nil)
  return err.kind
end
out.failures = {
  kind("not a url"),
  kind("http://127.0.0.1/socket"),
  kind(base .. "/socket", { headers = { ["bad name"] = "x" } }),
  kind(base .. "/socket", { headers = { Upgrade = "h2c" } }),
}

-- a wrong argument is refused before anything is sent, with its place
local function wrong(...: any): string
  local ok, message = pcall(websocket.connect :: any, ...)
  assert(not ok)
  -- the first line: a traceback follows it
  return (assert(tostring(message):match("^[^\n]*")))
end
out.wrong = {
  wrong(nil),
  wrong(base .. "/socket", { origin = "x" }),
}

return out

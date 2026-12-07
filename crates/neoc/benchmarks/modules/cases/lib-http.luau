local http = require("@neoc/http")
local process = require("@neoc/process")

-- The benchmark runner already requires Python 3. This child serves fixed bytes on an OS-selected loopback port.
local script = [==[
import http.server
import json
import sys
import threading

body = json.dumps({"status": 202, "result": "accepted", "records": [
    {"id": i, "name": "build-" + str(i), "complete": True} for i in range(512)
]}, separators=(",", ":")).encode()

class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    disable_nagle_algorithm = True

    def log_message(self, *_):
        pass

    def do_HEAD(self):
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Content-Type", "application/json")
        self.end_headers()

    def do_GET(self):
        self.do_HEAD()
        self.wfile.write(body)

with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    def stop_on_eof():
        sys.stdin.buffer.read()
        server.shutdown()

    threading.Thread(target=stop_on_eof, daemon=True).start()
    print(server.server_port, flush=True)
    server.serve_forever()
]==]
local server = assert(process.spawn({ program = "python3", args = { "-u", "-c", script }, stdin = "piped" }))
local address = ""
while not address:find("\n", 1, true) do
    local text, err = server:read()
    assert(text, err)
    address ..= text
end
local port = assert(tonumber(address))
assert(port > 0 and port < 65536)
local url = "http://127.0.0.1:" .. port .. "/result"
local get = { timeout = 2 }
local head = { method = "HEAD", timeout = 2 }
local fields = { "status", "result", "missing" }
local failed, reason = http.fetch("not a URL", get)
assert(failed == nil and reason.kind == "invalid_url")
local short = assert(http.fetch(url, { max_body = 10, timeout = 2 }))
local body, limit = short:text()
assert(body == nil and limit.kind == "too_large")

return {
    { "fetch-and-select-fields-from-512-row-json", function()
        assert(server)
        local response = assert(http.fetch(url, get))
        local parsed = assert(response:json_fields(fields))
        return response.status == 200 and parsed:get("status") == 202 and parsed:get("result") == "accepted"
            and not parsed:has("missing") and not parsed:has("records")
    end, true },
    { "fetch-loopback-response-headers", function()
        local response = assert(http.fetch(url, head))
        return response.status == 200 and response:header("content-type") == "application/json"
    end, true },
}

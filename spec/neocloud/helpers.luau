--!nocheck
-- Black-box helpers for the NeoCloud suite (port of spec/neocloud/helpers.py): start nodes, talk to their public surface,
-- build packages and fake a release host. Nothing here reads NeoCloud's code; it speaks HTTP, JSON-RPC and the command line.
--
-- Conventions of the Luau port (the test files use these; Python name in brackets where it differs):
--
--   * Methods use colon syntax: `local node = t.node()` then `node:deploy(app, files, opts)`, `node:get(path, kw)`.
--   * Python's keyword arguments become a trailing options table `kw` (snake_case names as in Python):
--       node:request(method, path, kw)   kw = { json = <body>  [python json_body], data = <string bytes>, headers = {..},
--                                           token = <string> | false (no token) | nil (the node's own), timeout = <s>,
--                                           params = {..}, base = <url prefix> }
--       node:get(path, kw)  node:delete(path, kw)   node:post(path, body, kw)  node:put(path, body, kw)   (body = kw.json)
--       node:app(app, path?, kw)         kw.method defaults to "GET"; never sends the control token
--       node:deploy(app, files?, opts?)  files = { ["main.luau"] = code, .. } (default HELLO_OK main); opts = { apis = {..}
--                                           (default HTTP), grant = true (default; sends grant_declared), <any other body
--                                           field, e.g. crons = {..}, vars = {..}> }
--       node:deploy_package(app, blob, ctype, query?)   query default "?grant_declared=true"
--       node:logs(app, params?)  node:log_text(app, params?)  node:wait_log(app, pattern, timeout?, params?)
--         (`pattern` is a Lua pattern, or a function(message) -> boolean; python used a regex)
--       node:wait_app(app, predicate, path?, timeout?)    predicate(resp) -> boolean
--       node:rpc(method, params?, token?)  node:mcp_raw(tool, args?, token?)  node:mcp(tool, args?)   (token: false = none)
--       node:cli(args, kw)  args is a list of strings; kw = { cwd=, input=, token=, timeout=, env= }; returns { code, returncode,
--                           stdout, stderr }; `--url` and `--token` are appended as in Python
--   * Properties are fields or methods: node.name, node.port, node.url, node.token (api token or nil), node.data_dir,
--     node.root, node.binary; the log text is `node:log()` [python `node.log`]; `node:database()` returns a table with a
--     __tostring (the URL) that Node.new accepts as `database_url`.
--   * A node made directly: `local n = helpers.Node.new(binary, root, name, kw)` then `n:start()` ... `n:stop()`;
--     kw = { args=, env=, token=, database_url=, data_dir=, name_flag=, listen_host=, native_modules=, publish= }
--     [python **kwargs]. `publish` lists more ports the node listens on (bound at `helpers.bind_host()`); the docker target
--     publishes each on 127.0.0.1, a local node needs nothing.
--     Every node started is stopped at the end of the run (`helpers.stop_all()`, called by fixtures.luau through spec.onExit),
--     so a test that fails before its `stop()` does not leak a process.
--   * The process of a node: node:alive(), node:send_signal("TERM"|"KILL"|..), node:wait_exit(timeout) -> status or nil
--     [python n.proc.send_signal / n.proc.wait].
--   * Resp: { status, headers (lower-case names), text, data, error, r }.  `data` is parsed JSON as PLAIN tables
--     (no @std/json marker keys, so `for _, v in data.lines` and `#data.lines` work) and JSON null is nil;
--     it is the text when the body is not JSON. `error` is data.error as a string ("" when absent).
--   * An EMPTY table serialises as `[]`: send an empty object with `helpers.obj({})` (json.asObject marks a table in place and returns nothing; obj returns it). A top-level
--     request body `{}` given as kw.json / post() body is sent as `{}`.
--   * Lua truthiness differs from Python's: an empty list or "" is truthy, so a probe given to `until` must return nil
--     (not {} or "") for "not yet".
--   * HTTP is done with `curl` through proc.run (no redirects followed, `-m` timeout, connection failure raises): curl is the
--     one external dependency of the NeoCloud harness (present on macOS and CI runners). Fake servers are @lute/net servers
--     (`helpers.serve`); they only answer while the test is waiting in proc.run / proc.sleep / until.
--   * Archives: `make_targz(files, nested?)`, `make_zip(files)`, `make_bundle(code, header?)`; `files` is a table
--     name -> content (written sorted) or a list of { name, content } to keep an order.

local json = require("@std/json")
local net = require("@lute/net")
local process = require("@lute/process")
local task = require("@lute/task")
local proc = require("../harness/proc")
local spec = require("../harness/spec")
local target = require("../harness/target")
local archive = require("../harness/archive")
local runner = require("../harness/runner")

local M = {}

M.REPO = proc.repo
M.CRATE = proc.repo .. "/crates/neocloud"

--- How a node reaches a server the tests run on this machine: loopback, or (docker target) the host from a container.
function M.node_host(): string
	return if target.isDocker() then "host.docker.internal" else "127.0.0.1"
end

--- Where the tests' own servers listen: loopback, or every interface so that containers can reach them.
function M.bind_host(): string
	return if target.isDocker() then "0.0.0.0" else "127.0.0.1"
end

function M.free_port(): number
	local srv = net.server.serve({
		hostname = "127.0.0.1",
		port = 0,
		handler = function()
			return ""
		end,
	})
	local port = srv.port
	srv:close()
	return port
end

--- Poll `probe` until it returns something truthy (returned), or `timeout` passes (nil). Errors are misses.
function M.until_(probe: () -> any, timeout: number?, every: number?): any
	return proc.until_(probe, timeout or 15, every or 0.2)
end
M["until"] = M.until_

-- -- concurrency (python: concurrent.futures) -----------------------------------------------------------------------
-- `proc.run` yields, so calls started with `submit` / `map` really overlap (a curl each).

local Future = {}
Future.__index = Future

--- Start `fn(...)` concurrently: returns a future with `:done()` and `:result(timeout)` (raises what `fn` raised).
function M.submit(fn: (...any) -> any, ...: any): any
	local f = setmetatable({ finished = false }, Future)
	local args = table.pack(...)
	task.spawn(function()
		local ok, value = pcall(fn, table.unpack(args, 1, args.n))
		f.ok, f.value, f.finished = ok, value, true
	end)
	return f
end

function Future:done(): boolean
	return self.finished
end

function Future:result(timeout: number?): any
	if not M.until_(function()
		return if self.finished then true else nil
	end, timeout or 60, 0.02) then
		error("timed out waiting for a concurrent call", 2)
	end
	if not self.ok then
		error(self.value, 0)
	end
	return self.value
end

--- `[fn(item) for item in items]` with at most `width` calls at once (a ThreadPoolExecutor(width).map), in order.
function M.map(items: { any }, fn: (any, number) -> any, width: number?): { any }
	local results, nextIndex = {}, 1
	local workers = {}
	for _ = 1, math.min(width or #items, #items) do
		table.insert(
			workers,
			M.submit(function()
				while true do
					local i = nextIndex
					if i > #items then
						return
					end
					nextIndex += 1
					results[i] = fn(items[i], i)
				end
			end)
		)
	end
	for _, w in workers do
		w:result(600)
	end
	return results
end

function M.build_neocloud(): string
	local given = proc.getenv("NEOCLOUD_BIN")
	if given and given ~= "" then
		local p = proc.abs(given)
		assert(proc.exists(p), `NEOCLOUD_BIN={given} does not exist`)
		return p
	end
	local env = runner.hostEnv()
	env.NEOCLOUD_SKIP_CONSOLE_BUILD = "1"
	local built = proc.run({ "cargo", "build", "-p", "neocloud" }, { cwd = proc.repo, env = env, timeout = 3600 })
	assert(built.code == 0, "cargo build -p neocloud failed:\n" .. built.stderr)
	return runner.targetDir() .. "/debug/neocloud"
end

--- The parent environment without anything NEOCLOUD_* or Lua-path related: tests set what they mean.
function M.clean_env(extra: { [string]: string }?): { [string]: string }
	local env = {}
	for k, v in process.env do
		if string.sub(k, 1, 9) ~= "NEOCLOUD_" and k ~= "LUA_PATH" and k ~= "LUA_CPATH" and k ~= "GITHUB_TOKEN" then
			env[k] = v
		end
	end
	for k, v in extra or {} do
		env[k] = v
	end
	return env
end

-- -- JSON ---------------------------------------------------------------------------------------------------------

--- Parsed JSON as plain tables: marker keys removed, null becomes nil.
local function plain(v: any): any
	if type(v) ~= "table" then
		if v == json.null then
			return nil
		end
		return v
	end
	local out = {}
	local n = 0
	local keys = {}
	for k in v do
		table.insert(keys, k)
	end
	for _, k in keys do
		if type(k) ~= "userdata" then
			local value = plain(v[k])
			if value ~= nil then
				out[k] = value
			end
		end
	end
	return out
end
M.plain = plain

--- Serialize a request body; a top-level empty table is the object `{}`.
local function encode(body: any): string
	if type(body) == "table" and next(body) == nil then
		return "{}"
	end
	return json.serialize(body)
end

--- A table as a JSON object even when empty (`{}`); non-empty tables are objects already.
function M.obj(t: any): any
	local out = t or {}
	json.asObject(out)
	return out
end

--- A string as a JSON string literal (`json.dumps(text)`).
local function quoted(text: string): string
	return json.serialize(text)
end

-- -- responses ----------------------------------------------------------------------------------------------------

local Resp = {}
Resp.__index = Resp
Resp.__tostring = function(r)
	return `Resp({r.status} {string.format("%q", string.sub(r.text, 1, 400))})`
end
M.Resp = Resp

--- Build a Resp from a status, lower-case headers and the body text.
function M.resp(status: number, headers: { [string]: string }, text: string): any
	local self = setmetatable({ status = status, headers = headers, text = text, data = text }, Resp)
	self.r = self
	local ctype = headers["content-type"] or ""
	local first = string.sub(text, 1, 1)
	if string.find(ctype, "json", 1, true) or (ctype == "" and (first == "{" or first == "[")) then
		local ok, parsed = pcall(json.deserialize, text)
		if ok then
			self.data = plain(parsed)
		end
	end
	self.error = ""
	if type(self.data) == "table" and self.data.error ~= nil then
		self.error = tostring(self.data.error)
	end
	return self
end

M.McpError = {}
M.McpError.__index = M.McpError
M.McpError.__tostring = function(e)
	return e.message
end

local function mcpError(message: string): any
	return setmetatable({ message = message }, M.McpError)
end

-- -- curl ---------------------------------------------------------------------------------------------------------

local function urlencode(text: string): string
	return (string.gsub(text, "[^%w%-_%.~]", function(c)
		return string.format("%%%02X", string.byte(c))
	end))
end

local function withParams(url: string, params: { [string]: any }?): string
	if params == nil or next(params) == nil then
		return url
	end
	local keys = {}
	for k in params do
		table.insert(keys, k)
	end
	table.sort(keys)
	local parts = {}
	for _, k in keys do
		table.insert(parts, urlencode(tostring(k)) .. "=" .. urlencode(tostring(params[k])))
	end
	return url .. (if string.find(url, "?", 1, true) then "&" else "?") .. table.concat(parts, "&")
end

--- One HTTP request through curl. Returns a Resp; raises on a connection failure or timeout (like requests).
function M.http(method: string, url: string, o: { headers: { [string]: string }?, body: string?, timeout: number? }?): any
	local opts = o or {}
	local timeout = opts.timeout or 60
	local base = `{proc.scratch()}/http{math.floor(proc.clock() * 1e6)}-{math.random(1, 1000000)}`
	local bodyFile, headFile = base .. ".body", base .. ".head"
	local argv = { "curl", "-sS", "-g", "--noproxy", "*", "-m", tostring(timeout), "-o", bodyFile, "-D", headFile }
	if method == "HEAD" then
		table.insert(argv, "--head")
	else
		table.insert(argv, "-X")
		table.insert(argv, method)
	end
	local headers = {}
	for k, v in opts.headers or {} do
		headers[string.lower(k)] = v
	end
	if opts.body ~= nil then
		proc.write(base .. ".in", opts.body)
		table.insert(argv, "--data-binary")
		table.insert(argv, "@" .. base .. ".in")
		if headers["content-type"] == nil then
			table.insert(argv, "-H")
			table.insert(argv, "Content-Type:")
		end
	end
	table.insert(argv, "-H")
	table.insert(argv, "Expect:")
	local names = {}
	for k in headers do
		table.insert(names, k)
	end
	table.sort(names)
	for _, k in names do
		table.insert(argv, "-H")
		table.insert(argv, `{k}: {headers[k]}`)
	end
	table.insert(argv, url)
	local r = proc.run(argv, { timeout = timeout + 15 })
	local head = if proc.exists(headFile) then proc.read(headFile) else ""
	local text = if proc.exists(bodyFile) then proc.read(bodyFile) else ""
	if method == "HEAD" then
		text = "" -- `curl --head` writes the headers to -o as well: a HEAD answer has no body
	end
	for _, ext in { ".body", ".head", ".in" } do
		proc.remove(base .. ext)
	end
	if r.code ~= 0 then
		error(`{method} {url} failed (curl exit {r.code}): {string.gsub(r.stderr, "%s+$", "")}`, 2)
	end
	-- the last response block: curl writes one per status line (100-continue, redirects it was not told to follow)
	local block = ""
	for chunk in string.gmatch(head .. "\r\n\r\n", "(.-)\r?\n\r?\n") do
		if chunk ~= "" then
			block = chunk
		end
	end
	local status = 0
	local hs: { [string]: string } = {}
	local first = true
	for line in string.gmatch(block .. "\n", "([^\n]*)\n") do
		line = string.gsub(line, "\r$", "")
		if first then
			status = tonumber(string.match(line, "^HTTP/%S+%s+(%d+)")) or 0
			first = false
		else
			local k, v = string.match(line, "^([^:]+):%s*(.*)$")
			if k then
				k = string.lower(k)
				hs[k] = if hs[k] then hs[k] .. ", " .. v else v
			end
		end
	end
	return M.resp(status, hs, text)
end

--- A tiny HTTP server for the tests: `handler(req)` gets { method, path, query, headers (lower-case), body, header(name) } and
--- returns a string or { status, body, headers }. Returns { port, origin, close() }. It answers while a test waits.
function M.serve(handler: (any) -> any): any
	local srv = net.server.serve({
		hostname = M.bind_host(),
		port = 0,
		handler = function(req)
			local headers = {}
			for k, v in req.headers or {} do
				headers[string.lower(k)] = v
			end
			req.headers = headers
			function req.header(name: string): string?
				return headers[string.lower(name)]
			end
			return handler(req)
		end,
	})
	return {
		port = srv.port,
		origin = `http://{M.node_host()}:{srv.port}`,
		close = function()
			srv:close()
		end,
	}
end

-- -- nodes --------------------------------------------------------------------------------------------------------

local started: { any } = {}
local counter = 0
local seeded = false

--- Stop every node this run started (and, docker target, remove its container).
function M.stop_all()
	for i = #started, 1, -1 do
		pcall(function()
			started[i]:dispose()
		end)
	end
	started = {}
end

--- Register a node to be stopped at the end of the run (a node's `start()` does it itself).
function M.track(node: any)
	if not table.find(started, node) then
		table.insert(started, node)
	end
end

local Node = {}
Node.__index = Node
M.Node = Node

--- `Node.new(binary, root, name, kw)`: one `neocloud serve` on a free loopback port in a scratch data dir (docker target: a
--- DockerNode, a container of a Compose stack, behind the same interface).
function Node.new(binary: string, root: string, name: string, kw: any?): any
	local o = kw or {}
	if target.isDocker() then
		return require("./dockernode").new(binary, root, name, o)
	end
	local self = setmetatable({}, Node)
	self.listen_host = o.listen_host or "127.0.0.1"
	self.binary, self.root, self.name = binary, root, name
	self.name_flag = if o.name_flag == nil then true else o.name_flag
	self.extra_args = table.clone(o.args or {})
	self.extra_env = table.clone(o.env or {})
	self:_set_native_module_path(o.native_modules)
	self.api_token = o.token
	self.token = o.token -- what the node requires, or nil for an open API
	self.database_url = o.database_url
	self.port = M.free_port()
	self.url = `http://127.0.0.1:{self.port}`
	self.data_dir = o.data_dir or `{root}/data-{name}`
	self.bg = nil
	self.bgs = {}
	self._counter = 0
	return self
end

--- The synthetic native fixtures as seen by Lua inside this node.
function Node:_set_native_module_path(directory: string?)
	local native = require("../harness/native")
	self.native_module_path = directory
	if directory ~= nil then
		self.extra_env["LUA_CPATH"] = `{directory}/?.{native.ext()}`
	end
end

--- What the node wrote to stderr so far, across restarts.
function Node:log(): string
	local parts = {}
	for _, bg in self.bgs do
		table.insert(parts, proc.stderr(bg))
	end
	return table.concat(parts)
end

function Node:alive(): boolean
	return self.bg ~= nil and proc.alive(self.bg)
end

--- Send a signal ("TERM", "KILL", "INT", "HUP"...) to the node's process.
function Node:send_signal(name: string)
	assert(self.bg, "the node is not running")
	proc.signal(self.bg, name)
end

--- Wait for the node's process to exit: its status (128 + N when signalled), or nil on timeout.
function Node:wait_exit(timeout: number?): number?
	assert(self.bg, "the node is not running")
	return proc.wait(self.bg, timeout or 30)
end

function Node:start(timeout: number?): any
	local cmd = { self.binary, "serve", "--listen", `{self.listen_host}:{self.port}`, "--data-dir", self.data_dir }
	if self.name_flag then
		table.insert(cmd, "--node")
		table.insert(cmd, self.name)
	end
	if self.database_url then
		table.insert(cmd, "--database-url")
		table.insert(cmd, tostring(self.database_url))
		local key = if type(self.database_url) == "table" then self.database_url.cluster_key else nil
		if key and not table.find(self.extra_args, "--cluster-key") then
			table.insert(cmd, "--cluster-key")
			table.insert(cmd, key)
		end
	end
	for _, a in self.extra_args do
		table.insert(cmd, a)
	end
	local env = M.clean_env(self.extra_env)
	if self.api_token then
		env.NEOCLOUD_API_TOKEN = self.api_token
	end
	self.bg = proc.spawn(cmd, { env = env })
	table.insert(self.bgs, self.bg)
	M.track(self)
	local deadline = proc.clock() + (timeout or 120)
	local ok = false
	while proc.clock() < deadline do
		if not proc.alive(self.bg) then
			proc.sleep(0.3)
			self.bg = nil
			error(`node {self.name} exited early:\n{string.sub(self:log(), -3000)}`, 2)
		end
		local good, r = pcall(function()
			return self:healthz()
		end)
		ok = good and r.status == 200
		if ok then
			break
		end
		proc.sleep(0.3)
	end
	if not ok then
		local log = string.sub(self:log(), -3000)
		self:stop()
		error(`node {self.name} did not become healthy:\n{log}`, 2)
	end
	return self
end

function Node:stop()
	local bg = self.bg
	if bg == nil then
		return
	end
	if proc.alive(bg) then
		proc.signal(bg, "TERM")
		if proc.wait(bg, 30) == nil then
			proc.signal(bg, "KILL")
			proc.wait(bg, 10)
		end
	end
	self.bg = nil
end

function Node:kill()
	if self.bg ~= nil and proc.alive(self.bg) then
		proc.signal(self.bg, "KILL")
		proc.wait(self.bg, 10)
	end
	self.bg = nil
end

function Node:restart(): any
	self:stop()
	return self:start()
end

--- Finished with this node for good: stop it (docker target: and remove its container, and its stack when it is the last).
function Node:dispose()
	self:stop()
end

-- -- http ---------------------------------------------------------------------------------------------------------

--- The authorization header for `token`: nil = the node's own token, false = none.
function Node:headers(token: any): { [string]: string }
	local t = token
	if t == nil then
		t = self.api_token
	end
	return if t then { authorization = `Bearer {t}` } else {}
end

function Node:request(method: string, path: string, kw: any?): any
	local o = kw or {}
	local h = self:headers(o.token)
	for k, v in o.headers or {} do
		h[string.lower(k)] = v
	end
	local body = nil
	if o.json ~= nil then
		body = encode(o.json)
		if h["content-type"] == nil then
			h["content-type"] = "application/json"
		end
	end
	if o.data ~= nil then
		body = o.data
	end
	local url = withParams((o.base or self.url) .. path, o.params)
	return M.http(method, url, { headers = h, body = body, timeout = o.timeout or 60 })
end

function Node:get(path: string, kw: any?): any
	return self:request("GET", path, kw)
end

function Node:post(path: string, body: any?, kw: any?): any
	local o = table.clone(kw or {})
	o.json = body
	return self:request("POST", path, o)
end

function Node:put(path: string, body: any?, kw: any?): any
	local o = table.clone(kw or {})
	o.json = body
	return self:request("PUT", path, o)
end

function Node:delete(path: string, kw: any?): any
	return self:request("DELETE", path, kw)
end

function Node:healthz(): any
	return self:get("/api/healthz", { token = false, timeout = 3 })
end

--- A request to an app by its path route (no control token: apps are outside the API's guard).
function Node:app(app: string, path: string?, kw: any?): any
	local o = table.clone(kw or {})
	local method = o.method or "GET"
	o.method = nil
	o.token = false
	return self:request(method, `/apps/{app}{path or "/"}`, o)
end

-- -- control API shortcuts ------------------------------------------------------------------------------------------

function Node:deploy(app: string, files: any?, opts: any?): any
	local o = table.clone(opts or {})
	local grant = o.grant
	o.grant = nil
	local apis = o.apis
	o.apis = nil
	local body: { [string]: any } = {}
	body.files = M.obj(files or { ["main.luau"] = M.HELLO_OK })
	body.apis = apis or M.HTTP
	if grant ~= false then
		body.grant_declared = true
	end
	for k, v in o do
		body[k] = v
	end
	return self:post(`/api/apps/{app}/deployments`, body)
end

function Node:deploy_package(app: string, blob: string, ctype: string, query: string?): any
	return self:post(`/api/apps/{app}/deployments{query or "?grant_declared=true"}`, nil, { data = blob, headers = { ["content-type"] = ctype } })
end

function Node:grants(app: string): any
	return self:get(`/api/apps/{app}/grants`).data
end

function Node:history(app: string): { any }
	local data = self:get(`/api/apps/{app}/grants-history`).data
	return if type(data) == "table" then data.history or {} else {}
end

function Node:logs(app: string, params: { [string]: any }?): { any }
	local r = self:get(`/api/apps/{app}/logs`, { params = if params and next(params) then params else { limit = "200" } })
	return if type(r.data) == "table" then r.data.lines or {} else {}
end

function Node:log_text(app: string, params: { [string]: any }?): string
	local out = {}
	for _, l in self:logs(app, params) do
		table.insert(out, l.message or "")
	end
	return table.concat(out, "\n")
end

--- The first log message of `app` matching `pattern` (a Lua pattern or a predicate), polled for `timeout` seconds; nil if none.
function Node:wait_log(app: string, pattern: any, timeout: number?, params: { [string]: any }?): string?
	local p = { limit = "200" }
	for k, v in params or {} do
		p[k] = v
	end
	return M.until_(function()
		for _, l in self:logs(app, p) do
			local m = l.message or ""
			local hit = if type(pattern) == "function" then pattern(m) else string.find(m, pattern) ~= nil
			if hit then
				return m
			end
		end
		return nil
	end, timeout or 10)
end

function Node:wait_app(app: string, predicate: (any) -> boolean, path: string?, timeout: number?): any
	return M.until_(function()
		local r = self:app(app, path)
		return if predicate(r) then r else nil
	end, timeout or 15, 0.25)
end

function Node:unique(prefix: string?): string
	if not seeded then
		math.randomseed(os.time() + math.floor(proc.clock() * 1e6))
		seeded = true
	end
	counter += 1
	return string.format("%s-%06x%d", prefix or "app", math.random(0, 0xFFFFFF), counter)
end

-- -- MCP ----------------------------------------------------------------------------------------------------------

function Node:rpc(method: string, params: any?, token: any?): any
	local body: { [string]: any } = { jsonrpc = "2.0", id = 1, method = method }
	if params ~= nil then
		body.params = params
	end
	return self:post("/mcp", body, { token = token })
end

function Node:mcp_raw(tool: string, args: any?, token: any?): any
	local r = self:rpc("tools/call", { name = tool, arguments = M.obj(args or {}) }, token)
	return r.data
end

--- Call an MCP tool: the parsed JSON of its text (or the text), or raises McpError with the tool's error text.
function Node:mcp(tool: string, args: any?): any
	local data = self:mcp_raw(tool, args)
	if type(data) ~= "table" then
		error(mcpError(tostring(data)), 0)
	end
	if data.error ~= nil then
		error(mcpError(tostring(if type(data.error) == "table" then json.serialize(data.error) else data.error)), 0)
	end
	local result = data.result
	local text = result.content[1].text
	if result.isError then
		error(mcpError(text), 0)
	end
	local ok, parsed = pcall(json.deserialize, text)
	if ok then
		return plain(parsed)
	end
	return text
end

-- -- command line -------------------------------------------------------------------------------------------------

function Node:cli(args: { string }, kw: any?): any
	local o = kw or {}
	local t = o.token
	if t == nil then
		t = self.api_token
	end
	local cmd = { self.binary }
	for _, a in args do
		table.insert(cmd, a)
	end
	table.insert(cmd, "--url")
	table.insert(cmd, self.url)
	if t then
		table.insert(cmd, "--token")
		table.insert(cmd, t)
	end
	local r = proc.run(cmd, { cwd = o.cwd, stdin = o.input, env = M.clean_env(o.env), timeout = o.timeout or 120 })
	return { code = r.code, returncode = r.code, stdout = r.stdout, stderr = r.stderr }
end

--- The node's own database URL, for starting a second node on the same store (embedded Postgres).
function Node:database(): any
	local password = spec.trim(proc.read(`{self.data_dir}/postgres.password`))
	local pid = spec.split(proc.read(`{self.data_dir}/postgres/postmaster.pid`), "\n")
	local url = `postgres://postgres:{password}@127.0.0.1:{spec.trim(pid[4])}/neocloud`
	-- a single node seals its secrets under a key it made itself; a node joining its database must be given it
	local keyFile = `{self.data_dir}/cluster.key`
	local key = if proc.isFile(keyFile) then spec.trim(proc.read(keyFile)) else nil
	return setmetatable({ url = url, cluster_key = key }, {
		__tostring = function(d)
			return d.url
		end,
	})
end

--- The embedded database's postmaster pid (a local node), for tests that kill it.
function Node:postmaster_pid(): number
	return tonumber(spec.split(proc.read(`{self.data_dir}/postgres/postmaster.pid`), "\n")[1]) :: number
end

--- The embedded database's port (a local node).
function Node:postgres_port(): number
	return tonumber(spec.trim(spec.split(proc.read(`{self.data_dir}/postgres/postmaster.pid`), "\n")[4])) :: number
end

-- -- app code -----------------------------------------------------------------------------------------------------

M.HELLO_OK = 'require("neocloud:http").on_request(function() return "ok" end)\n'
M.HTTP = { "neocloud:http" }
M.HTTP_ONLY = M.HTTP

function M.echo_app(text: string?): string
	return 'require("neocloud:http").on_request(function() return ' .. quoted(text or "ok") .. " end)\n"
end

--- An app answering every request with the Luau table expression `expr`.
function M.json_app(expr: string, extra: string?): string
	return 'local http = require("neocloud:http")\n' .. (extra or "") .. "\nhttp.on_request(function(req) return " .. expr .. " end)\n"
end

--- An app whose handler is `function(req)`: `routes` runs as a function body (so it may end in `return`), and when it returns
--- nothing the answer is a 404.
function M.routed(routes: string, header: string?): string
	return 'local http = require("neocloud:http")\n'
		.. (header or "")
		.. "\nhttp.on_request(function(req)\n  local answer = (function()\n"
		.. routes
		.. "\n  end)()\n  if answer ~= nil then return answer end\n  return http.response(404, \"not found\")\nend)\n"
end

function M.echo_text(text: string): string
	return M.echo_app(text)
end

-- -- packages -----------------------------------------------------------------------------------------------------

--- Write `files` (relative path -> text) under `root`; returns root.
function M.write_tree(root: string, files: { [string]: string }): string
	proc.mkdirp(root)
	for rel, text in files do
		proc.write(`{root}/{rel}`, text)
	end
	return root
end

function M.make_targz(files: any, nested: string?): string
	return archive.targz(files, if nested then nested .. "/" else nil)
end

function M.make_zip(files: any): string
	return archive.zip(files)
end

function M.make_bundle(code: string, header: any?): string
	return "--[[neoc-bundle 1\n" .. json.serialize(M.obj(header or {})) .. "\n]]\n" .. code
end

function M.manifest(fields: any): string
	return json.serialize(M.obj(fields))
end

-- -- a fake release host ------------------------------------------------------------------------------------------

local FakeHosts = {}
FakeHosts.__index = FakeHosts
M.FakeHosts = FakeHosts
FakeHosts.GH_TOKEN = "gh-token"
FakeHosts.GL_TOKEN = "gl-token"

--- A GitHub-shaped (/api/v3, private repo acme/apps) and a GitLab-shaped (/api/v4, project team/apps) release host plus a
--- storage origin they redirect to, on loopback ports. Fields as in Python: archives, releases (newest first), clock,
--- downloads, listings, unchanged, leaks, requests_seen, public; origins `gh_origin`, `gl_origin`; `close()`.
function FakeHosts.new(): any
	local self = setmetatable({}, FakeHosts)
	self.archives = {}
	self.releases = {}
	self.clock = 1793000000
	self.downloads, self.listings, self.unchanged = 0, 0, 0
	self.leaks = {}
	self.requests_seen = {}
	self.public = false
	self._made = 0
	self._servers = {}
	local function listen(handler: (any) -> any)
		local srv = M.serve(function(req)
			return handler(self, req)
		end)
		table.insert(self._servers, srv)
		return srv
	end
	self.storage = listen(FakeHosts._storage)
	self.github = listen(FakeHosts._github)
	self.gitlab = listen(FakeHosts._gitlab)
	self.gh_origin = self.github.origin
	self.gl_origin = self.gitlab.origin
	return self
end

function FakeHosts:close()
	for _, s in self._servers do
		s.close()
	end
	self._servers = {}
end

function FakeHosts:add_archive(blob: string): string
	self._made += 1
	local key = `a{self._made}`
	self.archives[key] = blob
	return key
end

--- `assets`: a table name -> bytes (sorted by name) or a list of { name, bytes } to keep an order; empty bytes = no key.
function FakeHosts:publish(tag: string, assets: any, prerelease: boolean?, upcoming: boolean?)
	self.clock += 3600
	local list = {}
	if #assets > 0 then
		for _, a in assets do
			table.insert(list, a)
		end
	else
		local names = {}
		for n in assets do
			table.insert(names, n)
		end
		table.sort(names)
		for _, n in names do
			table.insert(list, { n, assets[n] })
		end
	end
	local out = {}
	for _, a in list do
		table.insert(out, { name = a[1], key = if a[2] ~= "" then self:add_archive(a[2]) else "" })
	end
	table.insert(self.releases, 1, {
		tag = tag,
		prerelease = prerelease == true,
		upcoming = upcoming == true,
		published = os.date("!%Y-%m-%dT%H:%M:%SZ", self.clock),
		assets = out,
	})
end

function FakeHosts:etag(): string
	return `"{#self.releases}-{if self.releases[1] then self.releases[1].tag else ""}"`
end

local function jsonResp(status: number, obj: any, headers: { [string]: string }?)
	local h = { ["content-type"] = "application/json" }
	for k, v in headers or {} do
		h[k] = v
	end
	return { status = status, body = json.serialize(obj), headers = h }
end

function FakeHosts._storage(self: any, req: any)
	if req.headers["authorization"] or req.headers["private-token"] then
		table.insert(self.leaks, req.path)
	end
	local key = string.gsub(req.path, "^/+", "")
	if self.archives[key] then
		return { status = 200, body = self.archives[key], headers = { ["content-type"] = "application/octet-stream" } }
	end
	return { status = 404, body = "missing", headers = {} }
end

function FakeHosts._github(self: any, req: any)
	table.insert(self.requests_seen, withParams(req.path, req.query))
	local authed = req.headers["authorization"] == "Bearer " .. FakeHosts.GH_TOKEN or self.public
	local path = req.path
	local origin = self.github.origin
	if path == "/api/v3/rate_limit" then
		return jsonResp(200, { resources = { core = { remaining = 60 } } })
	end
	if path == "/api/v3/user" then
		return if authed then jsonResp(200, { login = "octo" }) else jsonResp(401, { message = "Bad credentials" })
	end
	if path == "/api/v3/repos/acme/apps/releases" then
		if not authed then
			return jsonResp(404, { message = "Not Found" })
		end
		self.listings += 1
		local inm = req.headers["if-none-match"]
		if inm and inm == self:etag() then
			self.unchanged += 1
			return { status = 304, body = "", headers = {} }
		end
		local body = { { tag_name = "v9-draft", draft = true, assets = {} } }
		for i, r in self.releases do
			local assets = {}
			for j, a in r.assets do
				table.insert(assets, { name = a.name, url = `{origin}/api/v3/repos/acme/apps/releases/assets/{i - 1}-{j - 1}-{a.key}`, size = 1 })
			end
			table.insert(body, {
				tag_name = r.tag,
				name = "Release " .. r.tag,
				draft = false,
				prerelease = r.prerelease,
				published_at = r.published,
				html_url = "https://ghe.example/acme/apps/releases/tag/" .. r.tag,
				assets = assets,
			})
		end
		return jsonResp(200, body, { etag = self:etag() })
	end
	local key = string.match(path, "^/api/v3/repos/acme/apps/releases/assets/%d+%-%d+%-(.+)$")
	if key then
		if not authed or req.headers["accept"] ~= "application/octet-stream" then
			return jsonResp(404, { message = "Not Found" })
		end
		self.downloads += 1
		return { status = 302, body = "", headers = { location = `{self.storage.origin}/{key}` } }
	end
	return jsonResp(404, { message = "Not Found" })
end

function FakeHosts._gitlab(self: any, req: any)
	local authed = req.headers["private-token"] == FakeHosts.GL_TOKEN
	local path = req.path
	local origin = self.gitlab.origin
	if path == "/api/v4/user" then
		return if authed then jsonResp(200, { username = "root" }) else jsonResp(401, { message = "401 Unauthorized" })
	end
	if path == "/api/v4/projects/team%2Fapps/releases" then
		if not authed then
			return jsonResp(404, { message = "404 Project Not Found" })
		end
		local out = {}
		for _, r in self.releases do
			local links = {}
			for _, a in r.assets do
				if a.key ~= "" then
					table.insert(links, { name = a.name, url = `{origin}/api/v4/projects/7/packages/generic/apps/{r.tag}/{a.key}` })
				end
			end
			if r.assets[1] and r.assets[1].key ~= "" then
				table.insert(links, { name = "mirror.tar.gz", url = `{self.storage.origin}/{r.assets[1].key}` })
			end
			table.insert(out, {
				tag_name = r.tag,
				name = r.tag,
				released_at = r.published,
				upcoming_release = r.upcoming == true,
				_links = { self = "https://gitlab.example/team/apps/-/releases/" .. r.tag },
				assets = { sources = {}, links = links },
			})
		end
		return jsonResp(200, out)
	end
	local key = string.match(path, "^/api/v4/projects/7/packages/generic/apps/[^/]+/(.+)$")
	if key and authed and self.archives[key] then
		self.downloads += 1
		return { status = 200, body = self.archives[key], headers = { ["content-type"] = "application/octet-stream" } }
	end
	return jsonResp(404, { message = "404 Not Found" })
end

--- `sorted(a) == sorted(b)` for two lists of strings.
function M.same(a: { string }?, b: { string }?): boolean
	local x, y = table.clone(a or {}), table.clone(b or {})
	table.sort(x)
	table.sort(y)
	return spec.same(x, y)
end

--- A release archive of a tiny app that answers `version`. opts = { apis=, kind = "tar.gz"|"zip"|"bundle", nested=,
--- broken = true (leaves out the entry module), extra = { file = text }, body = code }.
function M.app_archive(version: string, opts: any?): string
	local o = opts or {}
	local apis = o.apis or M.HTTP_ONLY
	local ver = string.gsub(version, "^v+", "")
	local files: { [string]: string } = {
		["neocloud.json"] = M.manifest({ name = "App", version = ver, description = "v" .. version, apis = apis }),
	}
	if not o.broken then
		files["main.luau"] = o.body or M.echo_text(version)
	end
	for k, v in o.extra or {} do
		files[k] = v
	end
	local kind = o.kind or "tar.gz"
	if kind == "zip" then
		return M.make_zip(files)
	elseif kind == "bundle" then
		return M.make_bundle(o.body or M.echo_text(version), { name = "App", version = ver, apis = apis })
	end
	return M.make_targz(files, o.nested)
end

function M.view(node: any, app: string): any
	return node:get(`/api/apps/{app}/source`).data
end

function M.release_of(v: any, tag: string): any?
	for _, r in v.releases or {} do
		if r.tag == tag then
			return r
		end
	end
	return nil
end

--- Run a query straight against a node's Postgres with the server's own psql; nil when unavailable.
function M.psql(node: any, sql: string): string?
	if target.isDocker() then
		return node.stack:psql(sql)
	end
	local found = proc.sh('ls -d "$HOME"/.neocloud/postgres-server/*/bin/psql 2>/dev/null | sort | tail -1')
	local psql = spec.trim(found.stdout)
	if psql == "" then
		return nil
	end
	local password = spec.trim(proc.read(`{node.data_dir}/postgres.password`))
	local env = runner.hostEnv()
	env.PGPASSWORD = password
	local out = proc.run(
		{ psql, "-h", "127.0.0.1", "-p", tostring(node:postgres_port()), "-U", "postgres", "-d", "neocloud", "-tAc", sql },
		{ env = env, timeout = 60 }
	)
	return if out.code == 0 then spec.trim(out.stdout) else nil
end

return M

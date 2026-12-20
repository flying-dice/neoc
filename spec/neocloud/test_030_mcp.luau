--!nocheck
-- Story 030: Operate NeoCloud as an agent (MCP).

local helpers = require("./helpers")
local json = require("@std/json")

local STORY = { "neocloud", "030" }
local HTTP, app_archive, echo_app, until_ = helpers.HTTP, helpers.app_archive, helpers.echo_app, helpers.until_
local ALL_TOOLS = {
	"platform_info", "cluster_status", "list_apps", "list_revisions", "deploy_app", "catalog_app", "sync_releases",
	"deploy_release", "accept_release", "list_grants", "grant_module", "revoke_module", "grant_history", "rollback_app",
	"invoke_app", "read_logs", "list_secrets", "set_secret", "delete_secret", "kv_list", "kv_delete", "sql", "send_queue_message",
	"queue_status", "redrive_dead_letters", "list_adapters", "list_projects", "init_app", "delete_app", "get_revision",
	"add_source", "remove_source", "set_grants", "install_adapter", "set_adapter_active", "remove_adapter",
}
local NOOP_ADAPTER = "return { export_batch = function(batch) end }"

local function concat(a, b)
	local out = table.clone(a)
	for _, v in b do
		table.insert(out, v)
	end
	return out
end

--- Python's `v in x`: an element of a list, or a key of an object.
local function has(list, v): boolean
	return table.find(list, v) ~= nil or list[v] ~= nil
end

--- An app deployed directly plus a catalog app with two releases (v1 live, v2 held) on a fake host: made on first use.
local worldValue = nil
local function world(spec, t)
	if worldValue == nil then
		local hosts = helpers.FakeHosts.new()
		spec.onExit(function()
			hosts:close()
		end)
		local n = t.source_node()
		local direct = n:unique("agent")
		local code = 'local http = require("neocloud:http")\nlocal kv = require("neocloud:kv")\n'
			.. 'require("neocloud:queue").on_message("q", function() error("no") end)\n'
			.. 'http.on_request(function() kv.put("k", { v = 1 }) return "hi" end)\n'
		local r = n:deploy(direct, { ["main.luau"] = code }, {
			apis = concat(HTTP, { "neocloud:kv", "neocloud:queue" }),
			queues = { q = { max_retries = 0 } },
		})
		assert(r.status == 201, tostring(r))
		n:app(direct)
		hosts:publish("v1.0.0", { ["mcp-1.0.0.tar.gz"] = app_archive("v1.0.0") })
		local cat = n:unique("catalog")
		n:put(`/api/apps/{cat}/source`, { kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps", asset = "mcp-*" })
		n:post(`/api/apps/{cat}/source/releases/v1.0.0/accept`)
		hosts:publish("v2.0.0", { ["mcp-2.0.0.tar.gz"] = app_archive("v2.0.0", { apis = concat(HTTP, { "@neoc/json" }) }) })
		worldValue = { n = n, app = direct, cat = cat, hosts = hosts }
	end
	return worldValue
end

--- Deploy an app, delete it through MCP, and see it gone.
local function gone(n, name)
	n:deploy(name, nil, { apis = HTTP })
	return n:mcp("delete_app", { app = name }).deleted == true and not has(n:mcp("list_apps"), name)
end

local function add_source(n, hosts)
	local name = n:unique("src")
	local arguments = { app = name, kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps", asset = "mcp-*" }
	local result = n:rpc("tools/call", { name = "add_source", arguments = arguments }).data.result
	assert(not result.isError, json.serialize(result))
	local out = helpers.plain(json.deserialize(result.content[1].text))
	out.app = name
	return out
end

local function installed(n)
	local name = n:unique("mcpad")
	return n:mcp("install_adapter", { name = name, port = "telemetry", source = NOOP_ADAPTER })
end

local function toggled(n)
	local name = installed(n).name
	local ok, res = pcall(function()
		return n:mcp("set_adapter_active", { name = name, active = false }).active == false
	end)
	n:mcp("remove_adapter", { name = name })
	if not ok then
		error(res, 0)
	end
	return res
end

local function tools(node)
	local out = {}
	for _, t in node:rpc("tools/list").data.result.tools do
		table.insert(out, t.name)
	end
	return out
end

local function sorted(list)
	local out = table.clone(list)
	table.sort(out)
	return out
end

return function(spec)
	spec.test("mcp answers tool calls over stateless json rpc with the api token", { story = STORY, ac = 1 }, function(t)
		-- `/mcp` answers tool calls over stateless JSON-RPC with the same token as the API.
		local auth_node = t.auth_node()
		spec.eq(auth_node:rpc("tools/list", nil, false).status, 401)
		spec.eq(auth_node:rpc("tools/list", nil, "wrong").status, 401)
		local ok = auth_node:rpc("tools/list")
		spec.ok(ok.status == 200 and ok.data.jsonrpc == "2.0" and ok.data.id == 1 and #ok.data.result.tools == #ALL_TOOLS, ok)
		spec.ok(auth_node:mcp("list_apps") ~= nil)
		for _, version in { "2025-11-25", "2025-06-18", "2025-03-26" } do
			local r = auth_node:rpc("initialize", { protocolVersion = version })
			spec.ok(r.data.result.protocolVersion == version and r.data.result.serverInfo.name == "neocloud", r)
		end
		-- stateless: no session header is needed or handed out, and a fresh call works with nothing before it
		spec.ok(ok.headers["mcp-session-id"] == nil)
		spec.eq(auth_node:rpc("bogus").data.error.code, -32601)
	end)

	spec.test("the server lists exactly the documented tools", { story = STORY, ac = 2 }, function(t)
		-- Each operation in the API and MCP proposal is available as a tool (design 002 lists them).
		local node = t.node()
		spec.eq(sorted(tools(node)), sorted(ALL_TOOLS))
		for _, tool in node:rpc("tools/list").data.result.tools do
			spec.ok(tool.description ~= nil and tool.description ~= "" and tool.inputSchema.type == "object", spec.show(tool))
		end
	end)

	for _, tool in ALL_TOOLS do
		spec.test(`every listed tool works [{tool}]`, { story = STORY, ac = 2 }, function(t)
			-- ...each listed tool does its operation.
			local w = world(spec, t)
			local n, app, cat, hosts = w.n, w.app, w.cat, w.hosts
			local grants_http = concat(HTTP, { "neocloud:kv", "neocloud:queue" })
			local calls: { [string]: () -> any } = {
				platform_info = function()
					return n:mcp("platform_info").adapters.cache == "postgres"
				end,
				cluster_status = function()
					return n:mcp("cluster_status")[1].name == "spec-source"
				end,
				list_apps = function()
					return has(n:mcp("list_apps"), app)
				end,
				list_revisions = function()
					return n:mcp("list_revisions", { app = app })[1].active == true
				end,
				deploy_app = function()
					return n:mcp("deploy_app", { app = n:unique("viamcp"), files = { ["main.luau"] = echo_app() }, apis = HTTP, grant_declared = true }).revision
				end,
				catalog_app = function()
					return n:mcp("catalog_app", { app = cat }).live == "v1.0.0"
				end,
				sync_releases = function()
					return n:mcp("sync_releases", { app = cat }).app == cat
				end,
				deploy_release = function()
					return n:mcp("deploy_release", { app = cat, tag = "v2.0.0" }).needs_approval == true
				end,
				accept_release = function()
					return n:mcp("accept_release", { app = cat, tag = "v2.0.0" }).live == true
				end,
				list_grants = function()
					return has(n:mcp("list_grants", { app = app }).granted, "neocloud:http")
				end,
				grant_module = function()
					return has(n:mcp("grant_module", { app = app, module = "@neoc/time" }).granted, "@neoc/time")
				end,
				revoke_module = function()
					return not has(n:mcp("revoke_module", { app = app, module = "@neoc/time" }).granted, "@neoc/time")
				end,
				grant_history = function()
					return n:mcp("grant_history", { app = app }).history[1].by == "mcp"
				end,
				rollback_app = function()
					return n:mcp("rollback_app", { app = app, revision = n:mcp("list_revisions", { app = app })[1].id }).held == false
				end,
				invoke_app = function()
					return n:mcp("invoke_app", { app = app, path = "/" }).body == "hi"
				end,
				read_logs = function()
					return until_(function()
						local r = n:mcp("read_logs", { app = app, limit = 5 })
						return if type(r) == "table" and next(r) == nil then nil else r -- python: an empty list is falsy
					end, 10)
				end,
				list_secrets = function()
					return n:mcp("list_secrets", { app = app }) ~= nil
				end,
				set_secret = function()
					return n:mcp("set_secret", { app = app, name = "S", value = "v" }) ~= nil and has(n:mcp("list_secrets", { app = app }), "S")
				end,
				delete_secret = function()
					return n:mcp("delete_secret", { app = app, name = "S" }) ~= nil and not has(n:mcp("list_secrets", { app = app }), "S")
				end,
				kv_list = function()
					for _, e in n:mcp("kv_list", { app = app }) do
						if e.key == "k" then
							return true
						end
					end
					return false
				end,
				kv_delete = function()
					-- every request puts "k"; the request after the delete puts it back for the other tools
					n:mcp("invoke_app", { app = app, path = "/" })
					local deleted = n:mcp("kv_delete", { app = app, key = "k" })
					local again = n:mcp("kv_delete", { app = app, key = "k" })
					n:mcp("invoke_app", { app = app, path = "/" })
					return deleted.deleted == true and deleted.key == "k" and again.deleted == false
				end,
				sql = function()
					return n:mcp("sql", { app = app, sql = "select 1 as one" }).rows[1].one == 1
				end,
				send_queue_message = function()
					return type(n:mcp("send_queue_message", { app = app, queue = "q", body = { a = 1 } }).id) == "number"
				end,
				queue_status = function()
					return n:mcp("queue_status", { app = app }).dead_letters ~= nil
				end,
				redrive_dead_letters = function()
					return n:mcp("redrive_dead_letters", { app = app }).redriven ~= nil
				end,
				list_adapters = function()
					return type(n:mcp("list_adapters")) == "table"
				end,
				list_projects = function()
					return spec.contains(json.serialize(n:mcp("list_projects")), app)
				end,
				init_app = function()
					return n:mcp("init_app", { app = n:unique("tpl"), template = "hello" }).revision
				end,
				delete_app = function()
					return gone(n, n:unique("doomed"))
				end,
				get_revision = function()
					return n:mcp("get_revision", { app = app, revision = n:mcp("list_revisions", { app = app })[1].id }).files["main.luau"] ~= nil
				end,
				add_source = function()
					return add_source(n, hosts).location == "acme/apps"
				end,
				remove_source = function()
					return n:mcp("remove_source", { app = add_source(n, hosts).app }).removed == true
				end,
				set_grants = function()
					return helpers.same(n:mcp("set_grants", { app = app, modules = grants_http }).granted, grants_http)
				end,
				install_adapter = function()
					return n:mcp("remove_adapter", { name = installed(n).name }) ~= nil
				end,
				set_adapter_active = function()
					return toggled(n)
				end,
				remove_adapter = function()
					return n:mcp("remove_adapter", { name = installed(n).name }).removed
				end,
			}
			if tool == "grant_history" then
				n:mcp("grant_module", { app = app, module = "@neoc/csv" })
			end
			spec.ok(calls[tool](), tool)
		end)
	end

	for _, missing in { "list_projects", "add_source", "install_adapter", "init_app", "get_revision", "set_grants", "delete_app" } do
		spec.test(`every operation of the api is a tool [{missing}]`, { story = STORY, ac = 2 }, function(t)
			-- Each operation in the API and MCP proposal is available as a tool: (a tool for) the operation the REST API has and
			-- MCP lacks.
			spec.ok(has(tools(t.node()), missing), missing)
		end)
	end

	spec.test("deploys and rollbacks name the app and what changed", { story = STORY, ac = 3 }, function(t)
		-- A tool that changes something names the app and what changed in its result (deploys and rollbacks do).
		local w = world(spec, t)
		local n = w.n
		local name = n:unique("named")
		local out = n:mcp("deploy_app", { app = name, files = { ["main.luau"] = echo_app() }, apis = HTTP, grant_declared = true })
		spec.ok(out.app == name and out.revision ~= nil and spec.same(out.granted, HTTP), spec.show(out))
		local rb = n:mcp("rollback_app", { app = name, revision = out.revision })
		spec.ok(rb.app == name or spec.contains(json.serialize(rb), name), spec.show(rb))
	end)

	local changing = {
		{ "set_secret", { name = "A", value = "v" } },
		{ "delete_secret", { name = "A" } },
		{ "redrive_dead_letters", {} },
		{ "grant_module", { module = "@neoc/csv" } },
		{ "revoke_module", { module = "@neoc/csv" } },
	}
	for _, case in changing do
		local tool, args = case[1], case[2]
		spec.test(`every changing tool names the app [{tool}]`, { story = STORY, ac = 3 }, function(t)
			-- ...a tool that changes something names the app (the secret, redrive and grant tools too).
			local w = world(spec, t)
			local call = table.clone(args)
			call.app = w.app
			spec.has(json.serialize(w.n:mcp(tool, call)), w.app)
		end)
	end

	spec.test("a grant revoke or acceptance through mcp is recorded as mcp", { story = STORY, ac = 4 }, function(t)
		-- A grant, revoke or acceptance made through MCP is recorded as made by `mcp`, in the app's log and per app in the
		-- console.
		local w = world(spec, t)
		local n, app = w.n, w.app
		n:mcp("grant_module", { app = app, module = "@neoc/hex" })
		n:mcp("revoke_module", { app = app, module = "@neoc/hex" })
		n:mcp("deploy_app", { app = app, files = { ["main.luau"] = echo_app() }, apis = HTTP, grant = { "@neoc/diff" } })
		local by = {}
		for _, e in n:history(app) do
			by[`{e.module}|{e.action}`] = e.by
		end
		spec.ok(by["@neoc/hex|granted"] == "mcp" and by["@neoc/hex|revoked"] == "mcp" and by["@neoc/diff|granted"] == "mcp", spec.show(by))
		spec.ok(n:wait_log(app, "mcp added to the grants: @neoc/hex") ~= nil and n:wait_log(app, "mcp revoked @neoc/hex") ~= nil)
	end)

	spec.test("accepting a release through mcp is recorded as mcp", { story = STORY, ac = 4 }, function(t)
		-- ...acceptance (of a release, with `accept_release`).
		local hosts = t.hosts()
		local n = t.source_node()
		hosts:publish("v1.0.0", { ["acc-1.0.0.tar.gz"] = app_archive("v1.0.0", { apis = concat(HTTP, { "@neoc/csv" }) }) })
		local app = n:unique("accept")
		n:put(`/api/apps/{app}/source`, { kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps", asset = "acc-*" })
		spec.ok(n:mcp("accept_release", { app = app, tag = "v1.0.0" }).live == true)
		local found = false
		for _, e in n:history(app) do
			if e.by == "mcp" and e.module == "@neoc/csv" then
				found = true
			end
		end
		spec.ok(found)
	end)

	spec.test("the log line of an accepted release says it was mcp", { story = STORY, ac = 4 }, function(t)
		-- ...recorded as made by `mcp`, in the app's log (for an acceptance).
		local hosts = t.hosts()
		local n = t.source_node()
		hosts:publish("v1.0.0", { ["acc-1.0.0.tar.gz"] = app_archive("v1.0.0", { apis = concat(HTTP, { "@neoc/csv" }) }) })
		local app = n:unique("acceptlog")
		n:put(`/api/apps/{app}/source`, { kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps", asset = "acc-*" })
		n:mcp("accept_release", { app = app, tag = "v1.0.0" })
		spec.ok(n:wait_log(app, "accepted release v1%.0%.0") ~= nil)
		spec.has(n:log_text(app), "mcp")
	end)

	spec.test("a refusal from an operation says what to do next", { story = STORY, ac = 5 }, function(t)
		-- An error says what to do next (refusals from the operations do).
		local w = world(spec, t)
		local n, app = w.n, w.app
		local e = spec.raises(function()
			n:mcp("grant_module", { app = app, module = "@neoc/compile" })
		end)
		spec.has(e, "isn't a module NeoCloud offers")
		e = spec.raises(function()
			n:mcp("rollback_app", { app = app, revision = "deadbeef" })
		end)
		spec.has(e, "no such revision")
		e = spec.raises(function()
			n:mcp("deploy_app", { app = n:unique("x"), files = { ["main.luau"] = "x" }, apis = { "nope:module" } })
		end)
		spec.has(e, "nope:module")
	end)

	spec.test("a protocol error says what to do next", { story = STORY, ac = 5 }, function(t)
		-- ...an error says what to do next (an unknown tool names the tools that exist).
		local err = t.node():mcp_raw("no_such_tool").error.message
		spec.ok(spec.contains(err, "tools/list") or spec.contains(err, "list_apps") or spec.contains(string.lower(err), "available"), err)
	end)
end

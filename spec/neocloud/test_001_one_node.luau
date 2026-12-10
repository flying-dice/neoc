--!nocheck
-- Story 001: Run one node with no external services (port of test_001_one_node.py).

local helpers = require("./helpers")
local target = require("../harness/target")
local proc = require("../harness/proc")

local STORY = { "neocloud", "001" }
local HTTP, routed, Node = helpers.HTTP, helpers.routed, helpers.Node

local STATE_APP = routed(
	[[
  local kv = require("neocloud:kv")
  local sql = require("neocloud:sql")
  local env = require("neocloud:env")
  if req.path == "/seed" then
    kv.put("k", { v = 1 })
    sql.exec("CREATE TABLE IF NOT EXISTS t (v int)")
    sql.exec("INSERT INTO t VALUES (7)")
    return "seeded"
  elseif req.path == "/read" then
    local out = json.object()
    out:set("kv", kv.get("k"))
    out:set("sql", sql.query("SELECT v FROM t"))
    out:set("secret", env.get("S"))
    return out
  end]],
	'local json = require("@neoc/json")'
)

--- Does something listen on 127.0.0.1:`port`? (`socket.connect_ex(...) == 0`)
local function listening(port: number): boolean
	local r = proc.run({ "bash", "-c", `exec 3<>/dev/tcp/127.0.0.1/{port}` }, { timeout = 10 })
	return r.code == 0
end

local function fileSize(p: string): number
	local r = proc.sh(`stat -f %z '{p}' 2>/dev/null || stat -c %s '{p}'`)
	return tonumber((string.gsub(r.stdout, "%s+$", ""))) :: number
end

return function(spec)
	spec.test("a delayed first initialization and a repaired setup start a real embedded server", { story = STORY, ac = 6 }, function(t)
		if target.isDocker() then
			t:skip("the Docker target supplies its database separately")
		end
		local warm = t.fresh_node("spec-installed-server")
		local opts = proc.read(warm.data_dir .. "/postgres/postmaster.opts")
		local realBin = assert(string.match(opts, '^"?(.+)/postgres"? "%-D"'), opts)
		warm:stop()
		local cache = t:tmp()
		local version = assert(string.match(realBin, "/([^/]+)/bin$"), realBin)
		local bin = cache .. "/" .. version .. "/bin"
		local n = Node.new(t.neocloud_bin(), t:tmp(), "spec-slow-init", { env = { NEOCLOUD_POSTGRES_DIR = cache } })
		t:cleanup(function() n:stop() end)
		proc.write(n.data_dir .. "/postgres.password", "")
		-- initdb has already written postgresql.conf when this post-bootstrap error occurs.
		proc.write(bin .. "/initdb", "#!/bin/sh\nexec " .. proc.quote(realBin .. "/initdb")
			.. ' "$@" --no-clean -c shared_preload_libraries=missing_first_boot_fixture\n', "755")
		local ok = pcall(function() n:start() end)
		spec.ok(not ok)
		local log = n:log()
		spec.ok(string.find(log, "setting up embedded PostgreSQL", 1, true) ~= nil, log)
		spec.ok(string.find(log, n.data_dir, 1, true) ~= nil, log)
		spec.ok(string.find(log, "missing_first_boot_fixture", 1, true) ~= nil, log)
		spec.ok(not proc.exists(n.data_dir .. "/postgres"), "a failed initdb published its incomplete cluster")
		local password = proc.read(n.data_dir .. "/postgres.password")
		spec.ok(#password > 0, "first start did not repair the empty password file")
		proc.write(bin .. "/initdb", "#!/bin/sh\nsleep 6\nexec " .. proc.quote(realBin .. "/initdb") .. ' "$@"\n', "755")
		proc.write(bin .. "/pg_ctl", "#!/bin/sh\nexec " .. proc.quote(realBin .. "/pg_ctl") .. ' "$@"\n', "755")
		local began = proc.clock()
		n:start(60)
		spec.ok(proc.clock() - began < 60)
		spec.eq(n:healthz().status, 200)
		spec.ok(proc.read(n.data_dir .. "/postgres.password") == password, "setup retry changed the persisted password")
		n:stop()
		began = proc.clock()
		n:start(5)
		spec.ok(proc.clock() - began < 5)
		spec.eq(n:healthz().status, 200)
	end)

	spec.test("node answers on every surface within the start bounds", { story = STORY, ac = 1 }, function(t)
		-- `neocloud serve` with no database setting starts a node whose console, API, MCP and apps answer ... within 60
		-- seconds of a first start and within 5 seconds of later starts (the default address 127.0.0.1:8080 is a
		-- developer's own node here, so a free port stands in).
		local began = proc.clock()
		local n = t.fresh_node("spec-start")
		local first = proc.clock() - began
		spec.ok(first < 60, string.format("first start took %.1f s", first))
		n:deploy("hello")
		n:stop()
		began = proc.clock()
		n:start(30)
		local later = proc.clock() - began
		spec.ok(later < 5, string.format("a later start took %.1f s", later))
		spec.eq(n:get("/console/", { token = false }).status, 200)
		spec.eq(n:get("/api/apps").status, 200)
		spec.eq(n:rpc("tools/list").status, 200)
		spec.eq(n:app("hello").status, 200)
	end)

	spec.test("default listen address is loopback 8080", { story = STORY, ac = 1 }, function(t)
		-- ...answer on the default address (`127.0.0.1:8080`): the default is shown by --help.
		local out = proc.run({ t.neocloud_bin(), "serve", "--help" }).stdout
		spec.has(out, "127.0.0.1:8080")
	end)

	spec.test("first start downloads the database server once", { story = STORY, ac = 2 }, function(t)
		-- Install into an empty cache, then start another node from the same cache with the network proxy unavailable.
		local cold = proc.getenv("NEOCLOUD_SPEC_COLD_EMBEDDED")
		if target.isDocker() or cold == nil or cold == "" then
			t:skip("Needs the local embedded target with a fresh cache and network for the first install")
		end
		local cache
		if proc.getenv("NEOC_FEATURE_EMBEDDED_HOME_ISOLATED") == "1" then
			-- The benchmark creates this home per round, then the normal starts
			-- and dev mode reuse the release archive populated by this check.
			cache = `{proc.getenv("HOME")}/.neocloud/postgres-server`
		else
			cache = `{t:tmp()}/empty-postgres-server-cache`
		end
		spec.ok(not proc.exists(cache))
		local downloadEnv = { NEOCLOUD_POSTGRES_DIR = cache }
		local token = proc.getenv("GITHUB_TOKEN")
		if token and token ~= "" then
			downloadEnv.GITHUB_TOKEN = token
		end
		local began = proc.clock()
		local first = t.fresh_node("spec-cold-embedded", { env = downloadEnv })
		spec.ok(proc.clock() - began < 60)
		spec.eq(first:healthz().status, 200)
		local binaries = proc.find(cache, "bin/postgres")
		spec.eq(#binaries, 1, binaries)
		local binary = binaries[1]
		local installedMtime, installedSize = proc.mtime(binary), fileSize(binary)
		spec.ok(installedSize > 0)
		first:stop()

		-- Reject HTTP(S) egress on both common proxy settings, but let the parent
		-- test driver and the node use their normal loopback sockets.
		local proxy = "http://127.0.0.1:1"
		local blocked = {
			HTTP_PROXY = proxy, HTTPS_PROXY = proxy, ALL_PROXY = proxy,
			http_proxy = proxy, https_proxy = proxy, all_proxy = proxy, NO_PROXY = "", no_proxy = "",
			NEOCLOUD_POSTGRES_DIR = cache,
		}
		local warm = t.fresh_node("spec-reused-embedded", { env = blocked })
		spec.eq(warm:healthz().status, 200)
		spec.eq(proc.mtime(binary), installedMtime)
		spec.eq(fileSize(binary), installedSize)
	end)

	spec.test("state survives a restart", { story = STORY, ac = 3 }, function(t)
		-- State survives a restart: an app deployed before the node stopped serves again after it starts, with its KV, SQL
		-- data and secrets.
		local n = t.fresh_node("spec-state")
		local apis = { "neocloud:http", "neocloud:kv", "neocloud:sql", "neocloud:env", "@neoc/json" }
		spec.eq(n:deploy("keeper", { ["main.luau"] = STATE_APP }, { apis = apis }).status, 201)
		local put = n:put("/api/apps/keeper/secrets/S", { value = "shh" })
		spec.ok(put.status == 200 or put.status == 204, put)
		spec.eq(n:app("keeper", "/seed").data, "seeded")
		n:restart()
		local r = n:wait_app("keeper", function(x)
			return x.status == 200
		end, "/read", 20)
		spec.ok(r ~= nil, n:app("keeper", "/read"))
		spec.eq(r.data.kv, { v = 1 })
		spec.eq(r.data.sql, { { v = 7 } })
		spec.eq(r.data.secret, "shh")
	end)

	spec.test("a setting is a flag or an environment variable and empty means unset", { story = STORY, ac = 4 }, function(t)
		-- Every setting can be given as a flag or as an environment variable, and an empty value means unset (text
		-- settings: an empty API token leaves the API open, an empty database URL means the embedded Postgres).
		local env: { [string]: string } = {
			NEOCLOUD_NODE = "from-the-environment", NEOCLOUD_IDLE_EVICT_SECS = "77", NEOCLOUD_API_TOKEN = "",
			NEOCLOUD_DATABASE_URL = "", NEOCLOUD_VALKEY_URL = "", NEOCLOUD_KAFKA_BROKERS = "", NEOCLOUD_CLUSTER_KEY = "",
		}
		if target.isDocker() then
			env.NEOCLOUD_DATABASE_URL = nil -- empty would mean the embedded Postgres; the stack's node uses the stack's database
		end
		local n = Node.new(t.neocloud_bin(), t:tmp(), "unused", { name_flag = false, args = { "--pool-size", "3" }, env = env })
		t:cleanup(function()
			n:stop()
		end)
		n:start()
		local p = n:get("/api/platform", { token = false })
		spec.eq(p.data.node, "from-the-environment")
		spec.eq(p.data.limits.pool_size, 3)
		spec.eq(p.data.limits.idle_evict_secs, 77)
		spec.eq(p.data.security.api_token, false)
		spec.eq(p.data.security.secrets_encrypted, not target.isDocker(), "a single node makes its own key")
		spec.ok(p.data.adapters.cache == "postgres" and p.data.adapters.queue == "postgres", p)
	end)

	spec.test("an empty numeric setting means unset", { story = STORY, ac = 4 }, function(t)
		-- ...an empty value means unset: numeric and path settings (an empty NEOCLOUD_POOL_SIZE) too.
		local env: { [string]: string } = { NEOCLOUD_POOL_SIZE = "", NEOCLOUD_DATA_DIR = "" }
		if target.isDocker() then
			env.NEOCLOUD_DATA_DIR = nil -- the harness passes the container's own --data-dir flag
		end
		local n = Node.new(t.neocloud_bin(), t:tmp(), "emptynum", { env = env })
		t:cleanup(function()
			n:stop()
		end)
		n:start(60)
		spec.eq(n:get("/api/platform").data.limits.pool_size, 2)
	end)

	for _, sig in { { 15, "TERM" }, { 2, "INT" } } do
		local number, name = sig[1], sig[2]
		spec.test(`a node stops on a signal and stops its database [{number}]`, { story = STORY, ac = 5 }, function(t)
			-- A node can be stopped with Ctrl-C or SIGTERM and stops its embedded database with it.
			if target.isDocker() then
				t:skip("docker target: the stack's Postgres is a service of its own; the embedded database is the local target's")
			end
			local n = Node.new(t.neocloud_bin(), t:tmp(), `spec-stop-{number}`)
			t:cleanup(function()
				n:stop()
			end)
			n:start()
			local pgPort = n:postgres_port()
			spec.ok(listening(pgPort))
			n:send_signal(name)
			n:wait_exit(30)
			spec.ok(
				helpers.until_(function()
					return not listening(pgPort)
				end, 15),
				"the embedded database still listens"
			)
			spec.ok(not listening(n.port))
		end)
	end
end

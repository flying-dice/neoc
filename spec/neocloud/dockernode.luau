--!nocheck
-- `Node` for the docker target (port of spec/neocloud/dockernode.py): one container of a Compose stack, behind the same
-- interface as the local process. Not exercised in the Luau port's own runs (Docker is not waited on); ported faithfully.
--
-- `helpers.Node.new` returns this class when the suites run with `--target docker`. What maps to what:
--
--   start / stop / kill / restart   `compose up -d` / `stop` / `kill` / stop+start of the node's service
--   --listen, --data-dir, --node    the image's own settings; the node's name is NEOCLOUD_NODE
--   args, env                       the container's command (`serve <args>`) and environment
--   database_url                    `node:database()` is a stack DbUrl: a node given one joins that stack (one Postgres)
--   url                             http://127.0.0.1:<random free port>, published by the stack
--   publish                         more ports the node listens on (at 0.0.0.0, helpers.bind_host()), each published as itself
--   log                             `compose logs` of the container
--   cli()/binary                    a script that runs the image's `neocloud` on the stack's network (harness/dockerrun.luau)
--
-- The compose defaults meant for a developer's fleet (a cluster key, a 5 s call budget, a smaller heap, a pool of 2, ...) are
-- blanked, so a node starts with the product's own defaults, as the local process does; a test sets what it means.

local json = require("@std/json")
local proc = require("../harness/proc")
local target = require("../harness/target")
local dockerrun = require("../harness/dockerrun")
local stackmod = require("../harness/stack")
local helpers = require("./helpers")

local M = {}

-- text settings: empty means unset; numeric ones (and the app domain, a plain string with a default) have no such rule, so
-- they are removed (null) and the image's own default applies
local BLANKED = { "NEOCLOUD_CLUSTER_KEY", "NEOCLOUD_VALKEY_URL", "NEOCLOUD_KAFKA_BROKERS" }
local REMOVED =
	{ "NEOCLOUD_APP_DOMAIN", "NEOCLOUD_POOL_SIZE", "NEOCLOUD_IDLE_EVICT_SECS", "NEOCLOUD_CALL_BUDGET_MS", "NEOCLOUD_VM_MEMORY_MB" }

local DockerNode = setmetatable({}, { __index = helpers.Node })
DockerNode.__index = DockerNode
M.DockerNode = DockerNode

function M.new(_binary: string, root: string, name: string, o: any): any
	local self = setmetatable({}, DockerNode)
	self.listen_host = o.listen_host or "127.0.0.1"
	self.root, self.name = root, name
	self.name_flag = if o.name_flag == nil then true else o.name_flag
	self.extra_args = table.clone(o.args or {})
	self.extra_env = table.clone(o.env or {})
	self.native_module_source = o.native_modules
	self.publish = table.clone(o.publish or {})
	self:_set_native_module_path(if o.native_modules then "/spec-native-modules" else nil)
	self.api_token = o.token
	self.token = o.token
	self.database_url = o.database_url
	self.data_dir = o.data_dir or `{root}/data-{name}` -- nothing on the host: embedded-Postgres tests skip
	self.port = helpers.free_port()
	self.bg = nil
	self.bgs = {}
	self._counter = 0
	self.url = `http://127.0.0.1:{self.port}`
	if type(self.database_url) == "table" and self.database_url.stack then
		self.stack = self.database_url.stack
	else
		self.stack = stackmod.Stack.new(root)
	end
	self.service = self.stack:new_service()
	self.binary = dockerrun.writeWrapper(
		`{root}/bin-{self.stack.project}-{self.service}/neocloud`,
		target.image("neocloud"),
		target.basetemp(),
		self.stack:network(),
		{ [`http://127.0.0.1:{self.port}`] = `http://{self.service}:8080` },
		"/tmp"
	)
	return self
end

-- -- process ------------------------------------------------------------------------------------------------------

function DockerNode:_spec(): any
	local env: { [string]: any } = { NEOCLOUD_API_TOKEN = self.api_token or "" }
	for _, key in BLANKED do
		env[key] = ""
	end
	for _, key in REMOVED do
		env[key] = json.null
	end
	if self.name_flag then
		env.NEOCLOUD_NODE = self.name
	end
	if self.database_url and not (type(self.database_url) == "table" and self.database_url.stack) then
		env.NEOCLOUD_DATABASE_URL = tostring(self.database_url)
	end
	for k, v in self.extra_env do
		env[k] = v
	end
	local base = target.basetemp()
	local volumes = { `{base}:{base}:ro` }
	if self.native_module_source ~= nil then
		-- Mount just the fixture outside the run's private parent so the unprivileged node can traverse it.
		table.insert(volumes, `{self.native_module_source}:{self.native_module_path}:ro`)
	end
	local command = { "serve" }
	for _, a in self.extra_args do
		table.insert(command, a)
	end
	local ports = { `127.0.0.1:{self.port}:8080` }
	for _, port in self.publish do
		table.insert(ports, `127.0.0.1:{port}:{port}`)
	end
	return {
		environment = helpers.obj(env),
		command = command,
		ports = ports,
		volumes = volumes,
		extra_hosts = { "host.docker.internal:host-gateway" },
	}
end

function DockerNode:start(timeout: number?): any
	helpers.track(self)
	self.stack:define(self.service, self:_spec())
	if self.stack:state("postgres") ~= "running" then
		self.stack:ensure_database()
	end
	self.stack:up(self.service)
	local deadline = proc.clock() + (timeout or 120)
	while proc.clock() < deadline do
		local state = self.stack:state(self.service)
		if state == "exited" or state == "dead" then
			error(`node {self.name} exited early:\n{string.sub(self:log(), -3000)}`, 2)
		end
		local ok, r = pcall(function()
			return self:healthz()
		end)
		if ok and r.status == 200 then
			self.started = true
			return self
		end
		proc.sleep(0.3)
	end
	local log = string.sub(self:log(), -3000)
	self:stop()
	error(`node {self.name} did not become healthy:\n{log}`, 2)
end

function DockerNode:stop()
	self.stack:stop(self.service)
end

function DockerNode:kill()
	self.stack:kill(self.service)
end

function DockerNode:restart(): any
	self:stop()
	return self:start()
end

--- Remove the container; the stack too when no other node of it is left.
function DockerNode:dispose()
	self.stack:remove(self.service)
	if next(self.stack.services) == nil then
		self.stack:down()
	end
end

function DockerNode:log(): string
	return self.stack:logs(self.service)
end

function DockerNode:alive(): boolean
	return self.stack:state(self.service) == "running"
end

function DockerNode:send_signal(name: string)
	self.stack:compose({ "kill", "-s", name, self.service })
end

function DockerNode:wait_exit(timeout: number?): number?
	local deadline = proc.clock() + (timeout or 30)
	while proc.clock() < deadline do
		local state = self.stack:state(self.service)
		if state == "exited" or state == "dead" then
			-- the container's own status, as the local process's: a crash on the way down is not a clean exit
			return self.stack:exit_code(self.service)
		end
		proc.sleep(0.3)
	end
	return nil
end

function DockerNode:database(): any
	return stackmod.dbUrl(self.stack)
end

-- -- the embedded database does not exist here --------------------------------------------------------------------

function DockerNode:break_database()
	self.stack:stop_database()
end

return M

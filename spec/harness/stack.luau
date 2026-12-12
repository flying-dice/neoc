--!nocheck
-- A Docker Compose stack for the NeoCloud suites (port of spec/harness/stack.py): `crates/neocloud/compose.yaml`'s Postgres
-- plus the nodes of one cluster.
--
-- Every stack is its own Compose project (`spec-<pid>-<n>`) with ephemeral volumes and random host ports. The tests' nodes are
-- services added through a generated override file next to the shared compose file (which is not edited): each extends the
-- shared `node` service and sets its name, flags, environment and published port, so a node is exactly what the fleet runs,
-- minus the ingress. `down -v` removes everything, also when the run is interrupted (harness/target.luau).

local json = require("@std/json")
local process = require("@lute/process")
local proc = require("./proc")
local target = require("./target")

local M = {}

local function obj(t: any): any
	json.asObject(t) -- marks the table in place (returns nothing)
	return t
end

M.COMPOSE = proc.repo .. "/crates/neocloud/compose.yaml"
M.DB_URL = "postgres://neocloud:neocloud@postgres/neocloud"

--- The URL of a stack's Postgres as its nodes see it; remembers the stack, so a node given it joins that stack.
function M.dbUrl(stack: any): any
	return setmetatable({ url = M.DB_URL, stack = stack }, {
		__tostring = function(d)
			return d.url
		end,
	})
end

local Stack = {}
Stack.__index = Stack
M.Stack = Stack

local stackCounter = 0
local pid: number? = nil

function Stack.new(root: string): any
	stackCounter += 1
	if pid == nil then
		pid = proc.pid()
	end
	local self = setmetatable({}, Stack)
	self.project = `spec-{pid}-{stackCounter}`
	self.dir = `{root}/{self.project}`
	proc.mkdirp(self.dir)
	self.override = self.dir .. "/override.yaml"
	self.services = {}
	self.removed = false
	self._service_counter = 0
	target.registerProject(self.project)
	target.registerCleanup(function()
		self:down()
	end)
	return self
end

function Stack:network(): string
	return `{self.project}_fleet`
end

function Stack:new_service(): string
	self._service_counter += 1
	return `n{self._service_counter}`
end

-- -- compose ------------------------------------------------------------------------------------------------------

--- `docker compose <args>`: returns { code, stdout, stderr }; raises when it fails unless opts.check == false.
function Stack:compose(args: { string }, opts: { check: boolean?, timeout: number? }?): any
	local o = opts or {}
	local env = {}
	for k, v in process.env do
		if string.sub(k, 1, 9) ~= "NEOCLOUD_" then -- the host's settings are not the stack's
			env[k] = v
		end
	end
	env.NEOCLOUD_IMAGE = target.image("neocloud")
	env.NEOCLOUD_NODES = "1"
	env.COMPOSE_PROJECT_NAME = self.project
	local cmd = { "docker", "compose", "-p", self.project, "-f", M.COMPOSE }
	if next(self.services) ~= nil then
		proc.write(self.override, json.serialize(obj({ services = obj(self.services) })))
		table.insert(cmd, "-f")
		table.insert(cmd, self.override)
	end
	for _, a in args do
		table.insert(cmd, a)
	end
	local done = proc.run(cmd, { env = env, timeout = o.timeout or 300 })
	if o.check ~= false and done.code ~= 0 then
		local out = done.stdout .. done.stderr
		error(`docker compose {table.concat(args, " ")} failed in {self.project}:\n{string.sub(out, -3000)}`, 2)
	end
	return done
end

--- A node service: extends the shared `node`, with `spec` on top (environment, command, ports, volumes, extra_hosts).
--- A null environment value (remove the variable) is `json.null`.
function Stack:define(service: string, spec: { [string]: any })
	local base: { [string]: any } = {
		extends = { file = M.COMPOSE, service = "node" },
		depends_on = { postgres = { condition = "service_healthy" } },
		pull_policy = "never",
	}
	for k, v in spec do
		base[k] = v
	end
	self.services[service] = base
end

function Stack:up(service: string)
	self:compose({ "up", "-d", "--no-build", service })
end

function Stack:stop(service: string)
	self:compose({ "stop", "-t", "30", service }, { check = false })
end

function Stack:kill(service: string)
	self:compose({ "kill", service }, { check = false })
end

function Stack:remove(service: string)
	self:compose({ "rm", "-sf", "-v", service }, { check = false })
	self.services[service] = nil
end

function Stack:logs(service: string): string
	return self:compose({ "logs", "--no-color", "--no-log-prefix", service }, { check = false }).stdout
end

function Stack:state(service: string): string
	local done = self:compose({ "ps", "-a", "--format", "{{.State}}", service }, { check = false })
	return (string.gsub(string.gsub(done.stdout, "^%s+", ""), "%s+$", ""))
end

--- The exit status of a service's container once it has stopped (nil while it runs or when compose can't tell).
function Stack:exit_code(service: string): number?
	local done = self:compose({ "ps", "-a", "--format", "{{.ExitCode}}", service }, { check = false })
	return tonumber((string.gsub(done.stdout, "%s+", "")))
end

-- -- the database -------------------------------------------------------------------------------------------------

function Stack:ensure_database()
	self:compose({ "up", "-d", "--wait", "postgres" })
end

function Stack:psql(sql: string): string?
	local done = self:compose({ "exec", "-T", "postgres", "psql", "-U", "neocloud", "-d", "neocloud", "-tAc", sql }, { check = false })
	return if done.code == 0 then (string.gsub(string.gsub(done.stdout, "^%s+", ""), "%s+$", "")) else nil
end

function Stack:stop_database()
	self:compose({ "stop", "-t", "2", "postgres" })
end

-- -- teardown -----------------------------------------------------------------------------------------------------

function Stack:down()
	if self.removed then
		return
	end
	self.removed = true
	self:compose({ "down", "-v", "--remove-orphans", "-t", "2" }, { check = false, timeout = 180 })
end

return M

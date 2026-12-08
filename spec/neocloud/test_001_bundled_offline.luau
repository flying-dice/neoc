--!nocheck
-- Exercise the bundled Postgres build in a container with only loopback networking (port of test_001_bundled_offline.py).
-- Needs Docker and NEOCLOUD_OFFLINE_IMAGE (the bundled PostgreSQL build); skipped without it.

local proc = require("../harness/proc")

local DATA_DIR = "/var/lib/neocloud"
local INSTALL_DIR = `{DATA_DIR}/postgres-server`
local POSTMASTER_PID = `{DATA_DIR}/postgres/postmaster.pid`
local SERVER_PID = "/tmp/spec-neocloud.pid"

--- `docker <args>`; raises when it fails unless `check` is false (`subprocess.run(check=check)`).
local function docker(args: { string }, check: boolean?): any
	local cmd = { "docker" }
	for _, a in args do
		table.insert(cmd, a)
	end
	local r = proc.run(cmd, { timeout = 25 })
	if check ~= false and r.code ~= 0 then
		error(`docker {table.concat(args, " ")} failed ({r.code}):\n{r.stdout}\n{r.stderr}`, 2)
	end
	return r
end

local function inContainer(container: string, args: { string }, check: boolean?): any
	local cmd = { "exec", container }
	for _, a in args do
		table.insert(cmd, a)
	end
	return docker(cmd, check)
end

local function isDecimal(text: string): boolean
	return string.match(text, "^%d+$") ~= nil
end

local function startAndStop(spec: any, container: string, timeout: number)
	local began = proc.clock()
	local node = proc.spawn({ "docker", "exec", container, "sh", "-c", `echo "$$" > {SERVER_PID}; exec neocloud serve` }, {})
	local ok, err = pcall(function()
		local healthy = false
		while proc.clock() - began < timeout and proc.alive(node) do
			local response = inContainer(container, {
				"curl", "--max-time", "1", "-fsS", "-o", "/dev/null", "-w", "%{http_code}", "http://127.0.0.1:8080/api/healthz",
			}, false)
			if response.code == 0 and response.stdout == "200" then
				healthy = true
				break
			end
			proc.sleep(0.1)
		end
		if not healthy then
			spec.fail(`bundled node did not serve health within {timeout}s\n{proc.stderr(node)}{proc.stdout(node)}`)
		end

		local postgresPid = spec.lines(inContainer(container, { "cat", POSTMASTER_PID }).stdout)[1]
		spec.ok(isDecimal(postgresPid) and tonumber(postgresPid) > 1, postgresPid)
		inContainer(container, { "sh", "-c", 'kill -0 "$1"', "sh", postgresPid })
		local nodePid = spec.trim(inContainer(container, { "cat", SERVER_PID }).stdout)
		spec.ok(isDecimal(nodePid) and tonumber(nodePid) > 1, nodePid)
		inContainer(container, { "sh", "-c", 'kill -TERM "$1"', "sh", nodePid })
		spec.eq(proc.wait(node, 15), 0, "NeoCloud did not stop cleanly on SIGTERM")
		-- The supervisor is still running in the same PID namespace.
		inContainer(container, { "test", "!", "-e", POSTMASTER_PID })
		spec.ne(inContainer(container, { "sh", "-c", 'kill -0 "$1"', "sh", postgresPid }, false).code, 0)
	end)
	if proc.alive(node) then
		proc.signal(node, "KILL")
		proc.wait(node, 5)
	end
	if not ok then
		error(err, 0)
	end
end

local function installedPostgres(spec: any, container: string): string
	local found = spec.lines(inContainer(container, { "find", INSTALL_DIR, "-type", "f", "-path", "*/bin/postgres" }).stdout)
	spec.eq(#found, 1, found)
	return spec.trim(inContainer(container, { "stat", "-c", "%s:%y", found[1] }).stdout)
end

--- The `networkless_node` fixture: a container with `--network none`, checked to have nothing but loopback.
local function networklessNode(spec: any, t: any, start: string): string
	local image = proc.getenv("NEOCLOUD_OFFLINE_IMAGE")
	if image == nil or image == "" then
		t:skip("set NEOCLOUD_OFFLINE_IMAGE to the bundled PostgreSQL build")
	end
	local imageId = spec.trim(docker({ "image", "inspect", "--format", "{{.Id}}", image }).stdout)
	local container = spec.trim(docker({
		"run", "-d", "--init", "--network", "none", "--pull", "never", "--entrypoint", "/bin/sh",
		"-e", "NEOCLOUD_LISTEN=127.0.0.1:8080", imageId, "-c", "exec sleep infinity",
	}).stdout)
	t:cleanup(function()
		docker({ "rm", "-f", "-v", container }, false)
	end)
	spec.eq(spec.trim(docker({ "inspect", "--format", "{{.HostConfig.NetworkMode}}", container }).stdout), "none")
	-- Linux can create inactive tunnel devices even in an unconnected namespace.
	local links = spec.words(inContainer(container, {
		"sh", "-c", [[
            for link in /sys/class/net/*/flags; do
                read -r flags < "$link"
                if [ "$((flags & 1))" -ne 0 ]; then basename "$(dirname "$link")"; fi
            done
        ]],
	}).stdout)
	spec.eq(links, { "lo" })
	spec.eq(#spec.lines(inContainer(container, { "cat", "/proc/net/route" }).stdout), 1)
	for _, row in spec.lines(inContainer(container, { "cat", "/proc/net/ipv6_route" }).stdout) do
		local words = spec.words(row)
		spec.eq(words[#words], "lo", row)
	end
	inContainer(container, { "test", "!", "-e", INSTALL_DIR })
	inContainer(container, { "test", "!", "-e", `{DATA_DIR}/postgres` })
	if start == "warm" then
		startAndStop(spec, container, 60)
	end
	return container
end

return function(spec)
	for _, start in { "cold", "warm" } do
		spec.test(
			`the bundled build runs without a network [{start}]`,
			{ story = { "neocloud", "001" }, ac = 2 },
			function(t)
				-- A clean bundled install and a restart both serve health and stop their PostgreSQL child offline.
				local container = networklessNode(spec, t, start)
				if start == "cold" then
					startAndStop(spec, container, 60)
					spec.ok(tonumber(spec.split(installedPostgres(spec, container), ":")[1]) > 0)
				else
					local before = installedPostgres(spec, container)
					startAndStop(spec, container, 5)
					spec.eq(installedPostgres(spec, container), before)
				end
			end
		)
	end
end

--!nocheck
-- Story 024: opt-in traces from each neoc entry point.

local proc = require("../harness/proc")
local target = require("../harness/target")

local DIAGNOSTICS = proc.repo .. "/crates/neocloud/benchmarks/diagnostics"
local JAEGER = "jaegertracing/jaeger:2.23.0@sha256:3823829974ccfc2485d2e48b165579091f32295022ae80ca49704e2f4834116e"

local counter = 0

local function nonce(): string
	counter += 1
	return string.format("%x%x%d", os.time(), math.floor(proc.clock() * 1e6) % 0xffffff, counter)
end

local function stamp(offset: number): string
	return os.date("!%Y-%m-%dT%H:%M:%SZ", os.time() + offset)
end

local function trimmed(text: string): string
	return (string.gsub(string.gsub(text, "^%s+", ""), "%s+$", ""))
end

--- The standalone trace receiver (an isolated Jaeger in Docker), started on first use and stopped at the end of the run.
local receiver
local function traceReceiver(spec: any, t: any): { query: string, otlp: string }
	if receiver ~= nil then
		return receiver
	end
	if proc.which("docker") == nil or proc.run({ "docker", "info" }).code ~= 0 then
		t:skip("The standalone trace check needs a Docker daemon to run its isolated Jaeger receiver")
	end
	local folder = `{proc.scratch()}/cli-trace-receiver`
	proc.mkdirp(folder)
	local config = folder .. "/jaeger.yaml"
	proc.write(
		config,
		spec.replace(
			proc.read(DIAGNOSTICS .. "/jaeger.yaml"),
			"        endpoint: 0.0.0.0:4317",
			"        endpoint: 0.0.0.0:4317\n      http:\n        endpoint: 0.0.0.0:4318"
		)
	)
	local started = proc.run({
		"docker", "run", "-d", "--rm", "-p", "127.0.0.1::4318", "-p", "127.0.0.1::16686",
		"-v", `{config}:/etc/neoc/jaeger.yaml:ro`, JAEGER, "--config=/etc/neoc/jaeger.yaml",
	}, { timeout = 600 })
	assert(started.code == 0, "docker run failed:\n" .. started.stderr)
	local container = trimmed(started.stdout)
	spec.onExit(function()
		proc.run({ "docker", "stop", "-t", "1", container })
	end)
	local published = {}
	for _, port in { 4318, 16686 } do
		published[port] = trimmed(proc.run({ "docker", "port", container, tostring(port) }).stdout)
	end
	-- `docker port` prints one line per address family: the first is the IPv4 one
	for port, text in published do
		published[port] = trimmed((string.match(text, "[^\n]+")))
	end
	local query = `http://{published[16686]}`
	local otlp
	if target.isDocker() then
		-- Docker 29 dropped the top-level NetworkSettings.IPAddress: read it from the container's network
		local address = trimmed(
			proc.run({
				"docker", "inspect", "--format", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}", container,
			}).stdout
		)
		otlp = `http://{address}:4318`
	else
		otlp = `http://{published[4318]}`
	end
	local up = proc.until_(function()
		return proc.run({ "curl", "-sf", "--noproxy", "*", "-m", "1", query .. "/api/v3/services" }).code == 0
	end, 15, 0.1)
	assert(up, "the Jaeger query service did not come up")
	receiver = { query = query, otlp = otlp .. "/v1/traces" }
	return receiver
end

--- GET `url` with query `params` (no proxy): the status code and the body.
local function get(url: string, params: { { string } }): (number, string)
	local argv = { "curl", "-s", "--noproxy", "*", "-m", "4", "-G", "-w", "\n%{http_code}", url }
	for _, p in params do
		table.insert(argv, "--data-urlencode")
		table.insert(argv, `{p[1]}={p[2]}`)
	end
	local r = proc.run(argv, { timeout = 30 })
	local body, status = string.match(r.stdout, "^(.*)\n(%d+)$")
	return tonumber(status) or 0, body or r.stdout
end

return function(spec)
	-- Trace phases, durations and exit are available for four entry points with the bridge behind its separate switch.
	for _, mode in { "file", "eval", "package", "compiled" } do
		spec.test(`opt-in trace records execution phase duration and exit without script values [{mode}]`, { story = { "neoc", "024" }, ac = 8 }, function(t)
			local receiver = traceReceiver(spec, t)
			local query, otlp = receiver.query, receiver.otlp
			local sandbox = t.sandbox()
			-- run_mode
			local marker = "trace-private-" .. nonce()
			local code = `\n\tlocal tracer = require("@neoc/tracing")\n\ttracer.span("{marker}", \{ payload = "{marker}" }):in_scope(function() return 1 end)\n`
				.. `\trequire("@neoc/task").wait(0.001)\n\tprint("{marker}")\n\tif _NEOC_ARGS and _NEOC_ARGS[1] == "fail" then error("{marker}") end\n`
			local baseEnv = { NEOC_TRACE_ENDPOINT = false, NEOC_TRACE_BRIDGE = false }
			local exe: string? = nil
			local command: { string }
			if mode == "eval" then
				command = { "run", "--allow", "@neoc/tracing,@neoc/task", "-e", code }
			elseif mode == "file" then
				local name = sandbox:write(marker .. ".luau", code)
				command = { "run", "--allow", "@neoc/tracing,@neoc/task", name }
			elseif mode == "package" then
				local package = sandbox:makeZip(marker .. ".zip", { ["main.luau"] = code })
				command = { "run", "--allow", "@neoc/tracing,@neoc/task", package }
			else
				sandbox:write("compiled/main.luau", code)
				sandbox:write("compiled/neoc.json", '{"allow":["@neoc/tracing","@neoc/task"]}')
				local binary = sandbox:path("compiled") .. "/" .. marker
				local build = sandbox:neoc({ "compile", "compiled", "-o", binary })
				spec.eq(build.code, 0, build)
				exe = binary
				command = {}
			end

			for _, bridge in { false, true } do
				local service = "spec-neoc-" .. nonce()
				local startTime = stamp(-2)
				local arguments = if bridge then { "fail", marker } else { "pass", marker } -- every argument after the script is its own
				local args = {}
				for _, a in command do
					table.insert(args, a)
				end
				for _, a in arguments do
					table.insert(args, a)
				end
				local control = sandbox:neoc(args, { env = baseEnv, exe = exe })
				local env = {
					NEOC_TRACE_ENDPOINT = otlp,
					NEOC_TRACE_BRIDGE = if bridge then "1" else "0",
					OTEL_SERVICE_NAME = service,
				}
				local actual = sandbox:neoc(args, { env = env, exe = exe })
				spec.ok(
					actual.code == control.code and actual.stdout == control.stdout and actual.stderr == control.stderr,
					tostring(actual)
				)
				spec.ok(actual.code == (if bridge then 1 else 0) and spec.contains(actual.stdout, marker), actual)
				local spans = {}
				local deadline = proc.clock() + 8
				while #spans == 0 and proc.clock() < deadline do
					local status, text = get(query .. "/api/v3/traces", {
						{ "query.serviceName", service },
						{ "query.startTimeMin", startTime },
						{ "query.startTimeMax", stamp(60) },
						{ "query.searchDepth", "20" },
					})
					if status == 404 then
						proc.sleep(0.2)
						continue
					end
					spec.eq(status, 200, text)
					spec.ok(not spec.contains(text, marker), "the trace carries a script value")
					for _, line in spec.lines(text) do
						if spec.trim(line) ~= "" then
							for _, resource in spec.json.deserialize(line).result.resourceSpans do
								for _, scope in resource.scopeSpans do
									for _, span in scope.spans do
										table.insert(spans, span)
									end
								end
							end
						end
					end
				end
				local names = {}
				for _, span in spans do
					names[span.name] = true
				end
				for _, wanted in { "cli.run", "vm.execute", "vm.engine" } do
					spec.ok(names[wanted], `no {wanted} span in {#spans} spans`)
				end
				spec.eq(names["bridge.call"] == true, bridge)
				local roots = {}
				for _, span in spans do
					if span.name == "cli.run" then
						table.insert(roots, span)
					end
				end
				spec.eq(#roots, 1)
				local root = roots[1]
				local tags = {}
				for _, item in root.attributes do
					tags[item.key] = item.value
				end
				spec.eq(tags["mode"], { stringValue = mode })
				spec.eq(tonumber(tags["process.exit.code"].intValue), if bridge then 1 else 0)
				for _, span in spans do
					spec.ok(tonumber(span.endTimeUnixNano) >= tonumber(span.startTimeUnixNano))
				end
				spec.ok(tonumber(root.endTimeUnixNano) > tonumber(root.startTimeUnixNano))
			end
		end)
	end
end

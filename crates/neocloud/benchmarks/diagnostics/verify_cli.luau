--!nonstrict
-- Verify an ordinary neoc process against the loopback collector and Jaeger.
--
--   scripts/lute.sh run verify_cli.luau BINARY NEW_FOLDER
--
-- Lute's `process.run` has no timeout (Python's subprocess had 30 s), so a hung neoc is not cut short here.

local pylib = require("../../../neoc/benchmarks/lib/pylib")
local report = require("./report")
local process = require("@lute/process")
local task = require("@lute/task")

local verify_cli = {}

local function check(condition, message)
	if not condition then
		error("AssertionError: " .. tostring(message or ""), 0)
	end
end

local function uuidHex(): string
	local out = {}
	for _ = 1, 32 do
		table.insert(out, string.format("%x", math.random(0, 15)))
	end
	return table.concat(out)
end

local function tagsOf(span)
	local map = {}
	for _, item in span.tags do
		map[item.key] = item.value
	end
	return map
end

local function setOf(list)
	local set = {}
	for _, v in list do
		set[v] = true
	end
	return set
end

function verify_cli.verify(binary: string, folder: string)
	pylib.mkdirs(folder)
	local marker = "private-" .. uuidHex()
	local start = os.date("!%Y-%m-%dT%H:%M:%S") .. ".000000+00:00"
	local script = pylib.join(folder, marker .. ".luau")
	pylib.write(script, table.concat({
		"",
		'local trace = require("@neoc/tracing")',
		'trace.span("' .. marker .. '", {private = "' .. marker .. '"}):in_scope(function() return 1 end)',
		'require("@neoc/task").wait(.001)',
		"print(_NEOC_ARGS[1])",
		'if _NEOC_ARGS[2] == "fail" then error("' .. marker .. '") end',
		"",
	}, "\n"))
	for _, case in { { false, false }, { true, true } } do
		local bridge, fail = case[1], case[2]
		local service = "neoc-cli-" .. uuidHex()
		local out = pylib.join(folder, if bridge then "bridge" else "phases")
		pylib.mkdirs(out)
		local command = { binary, "run", "--allow", "@neoc/task,@neoc/tracing", script, marker, if fail then "fail" else "pass" }
		local env = {}
		for k, v in process.env do
			if k ~= "NEOC_TRACE_ENDPOINT" then
				env[k] = v
			end
		end
		local baseline = pylib.run(command, { env = env, replaceEnv = true })
		local traced = table.clone(env)
		traced.NEOC_TRACE_ENDPOINT = "http://127.0.0.1:4318/v1/traces"
		traced.OTEL_SERVICE_NAME = service
		traced.NEOC_TRACE_BRIDGE = if bridge then "1" else "0"
		local run = pylib.run(command, { env = traced, replaceEnv = true })
		check(run.code == baseline.code and run.stdout == baseline.stdout and run.stderr == baseline.stderr, "traced run differs from the baseline")
		check(run.code == (if fail then 1 else 0) and string.find(run.stdout, marker, 1, true), "unexpected run result")
		local deadline = pylib.nowNs() + 35e9
		local traces
		while true do
			traces = report.export(out, service, start)
			if #traces > 0 or pylib.nowNs() >= deadline then
				break
			end
			task.wait(1)
		end
		check(#traces == 1, "expected exactly one trace")
		local spans = traces[1].spans
		local names = {}
		for _, s in spans do
			names[s.operationName] = true
		end
		check(names["cli.run"] and names["vm.execute"] and names["vm.engine"], "missing spans")
		check((names["bridge.call"] == true) == bridge, "bridge.call presence")
		local root
		for _, s in spans do
			if s.operationName == "cli.run" then
				root = s
				break
			end
		end
		local tags = tagsOf(root)
		check(tostring(tags["process.exit.code"]) == (if fail then "1" else "0") and tags.mode == "file", "root span tags")
		local ids = {}
		for _, s in spans do
			ids[s.span_id] = true
		end
		local allowed = if bridge then { neoc_perf = true, neoc_bridge = true } else { neoc_perf = true }
		for _, s in spans do
			if s ~= root then
				check(ids[s.parent_id], "orphan span")
				check(allowed[tagsOf(s).target], "unexpected target")
			end
		end
		local raw = pylib.run({ "gzip", "-dc", pylib.join(out, "traces.ndjson.gz") }).stdout
		check(not string.find(raw, marker, 1, true), "private data in trace")
		for _, line in pylib.splitlines(raw) do
			for _, entry in pylib.loads(line).result.resourceSpans or {} do
				local attrs = {}
				for _, item in entry.resource.attributes or {} do
					attrs[item.key] = item.value
				end
				check(pylib.equal(attrs["neoc.runtime.name"], { stringValue = "neoc" }), "runtime name")
				check(pylib.equal(attrs["service.name"], { stringValue = service }), "service name")
			end
		end
		report.write_timeline(out, traces)
		local events = pylib.readJson(pylib.join(out, "timeline.json")).traceEvents
		local timelineNames = {}
		for _, e in events do
			if e.ph == "X" then
				timelineNames[e.name] = true
			end
		end
		for name in names do
			check(timelineNames[name], "timeline span " .. name)
		end
		for name in timelineNames do
			check(names[name], "timeline span " .. name)
		end
		pylib.write(pylib.join(out, "diagnostics.md"), report.summarize(traces))
		print(`Verified {#spans} spans for {service} (bridge={if bridge then "True" else "False"}, exit={run.code}). {out}`)
	end
end

function verify_cli.main(argv: { string }): number
	local args = pylib.parseArgs(argv, { { name = "binary" }, { name = "new_folder" } })
	if pylib.exists(args.new_folder) then
		error(`[Errno 17] File exists: '{args.new_folder}'`, 0)
	end
	verify_cli.verify(pylib.resolve(args.binary), args.new_folder)
	return 0
end

if pylib.isMain("verify_cli.luau") then
	pylib.exit(verify_cli.main)
end

return verify_cli

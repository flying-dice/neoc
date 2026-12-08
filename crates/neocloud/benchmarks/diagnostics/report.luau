--!nonstrict
-- Export a bounded Jaeger v3 capture and summarize retained request and standalone CLI traces.
--
--   scripts/lute.sh run report.luau FOLDER [SERVICE START]
--
-- Lute has no HTTP client and no gzip, so the export fetches with `curl` and reads and writes the capture's gzip
-- with the `gzip` program (both are on the benchmark hosts and in the Jaeger compose setup's host).

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local report = {}

local function fail(message: string)
	error(message, 0)
end

-- ---------------------------------------------------------------------------------------------------------------
-- Exact nanosecond arithmetic: the OTLP timestamps (~1.7e18) exceed a double's 2^53, so they are handled as decimal
-- strings and only the (small) differences and quotients become numbers.

local function digitsOf(value): string
	if type(value) == "number" then
		return string.format("%.0f", value)
	end
	return (string.gsub(tostring(value), "^%s*(%d+)%s*$", "%1"))
end

--- value (an integer in decimal) as high and low parts around 1e9.
local function split(value): (number, number)
	local digits = digitsOf(value)
	if not string.match(digits, "^%d+$") then
		fail(`invalid literal for int(): '{tostring(value)}'`)
	end
	if #digits <= 9 then
		return 0, tonumber(digits)
	end
	return tonumber(string.sub(digits, 1, -10)), tonumber(string.sub(digits, -9))
end

--- (end - start) / 1000, the way Python does it on exact integers.
local function microsBetween(start, finish): number
	local sh, sl = split(start)
	local eh, el = split(finish)
	return ((eh - sh) * 1e9 + (el - sl)) / 1000
end

--- value / 1000, correctly rounded.
local function micros(value): number
	local digits = digitsOf(value)
	if #digits <= 3 then
		return tonumber(digits) / 1000
	end
	return tonumber(string.sub(digits, 1, -4) .. "." .. string.sub(digits, -3)) :: number
end

local function intOf(value): number
	if type(value) == "number" then
		return math.floor(value)
	end
	local text = pylib.strip(tostring(value))
	if not string.match(text, "^[+-]?%d+$") then
		fail(`invalid literal for int() with base 10: '{tostring(value)}'`)
	end
	return tonumber(text) :: number
end

-- ---------------------------------------------------------------------------------------------------------------
-- HTTP and gzip

local function quotePlus(text: string): string
	return (string.gsub(text, "[^%w_%.%-~ ]", function(c)
		return string.format("%%%02X", string.byte(c))
	end):gsub(" ", "+"))
end

local function urlencode(pairs_list): string
	local parts = {}
	for _, pair in pairs_list do
		table.insert(parts, quotePlus(pair[1]) .. "=" .. quotePlus(tostring(pair[2])))
	end
	return table.concat(parts, "&")
end

--- GET `url` (the replaceable stand-in for urllib's urlopen): returns { status = n, lines = { ... } }.
function report.urlopen(url: string)
	local dir = pylib.mkdtemp("w50-http-")
	local body = pylib.join(dir, "body")
	local result = pylib.run({ "curl", "-sS", "-m", "60", "-o", body, "-w", "%{http_code}", url })
	if result.code ~= 0 then
		pylib.rmtree(dir)
		fail(`<urlopen error {pylib.strip(result.stderr)}>`)
	end
	local data = if pylib.exists(body) then pylib.read(body) else ""
	pylib.rmtree(dir)
	local lines = {}
	for line in string.gmatch(data, "[^\n]+") do
		table.insert(lines, line)
	end
	return { status = tonumber(result.stdout), lines = lines }
end

local function gzipWrite(path: string, text: string)
	local dir = pylib.mkdtemp("w50-gz-")
	local plain = pylib.join(dir, "plain")
	pylib.write(plain, text)
	local result = pylib.run({ "gzip", "-nc", plain })
	if result.code ~= 0 then
		pylib.rmtree(dir)
		fail("gzip failed: " .. result.stderr)
	end
	pylib.write(path, result.stdout)
	pylib.rmtree(dir)
end

local function gzipRead(path: string): string
	local result = pylib.run({ "gzip", "-dc", path })
	if result.code ~= 0 then
		fail("gzip failed: " .. result.stderr)
	end
	return result.stdout
end

function report.export(folder: string, service: string, start: string)
	local stamp = os.date("!%Y-%m-%dT%H:%M:%S") .. ".000000+00:00"
	-- Fetch long spans separately so a busy window of ordinary requests cannot crowd them out.
	local temporary = pylib.join(folder, "traces.partial.gz")
	local written = {}
	local extras = {
		{ { "query.durationMin", "1s" } },
		{ { "query.attributes", pylib.dumps({ ["http.response.status_code"] = "500" }) } },
		{},
	}
	for _, extra in extras do
		local pairs_list = {
			{ "query.serviceName", service }, { "query.startTimeMin", start }, { "query.startTimeMax", stamp },
			{ "query.searchDepth", 500 },
		}
		for _, pair in extra do
			table.insert(pairs_list, pair)
		end
		local response = report.urlopen("http://127.0.0.1:16686/api/v3/traces?" .. urlencode(pairs_list))
		if response.status == 404 then
			continue -- Jaeger returns 404 for a query with zero matching traces.
		elseif response.status >= 400 then
			fail(`HTTP Error {response.status}`)
		end
		for _, line in response.lines do
			local packet = pylib.loads(line)
			if packet.error ~= nil then
				fail(tostring(packet.error))
			end
			table.insert(written, pylib.strip(line) .. "\n")
		end
	end
	gzipWrite(temporary, table.concat(written))
	pylib.copy(temporary, pylib.join(folder, "traces.ndjson.gz"))
	pylib.remove(temporary)
	return report.read_traces(folder)
end

-- ---------------------------------------------------------------------------------------------------------------
-- Traces

function report.read_traces(folder: string)
	local order, byTrace = {}, {}
	local text = gzipRead(pylib.join(folder, "traces.ndjson.gz"))
	for line in string.gmatch(text, "[^\n]+") do
		local packet = pylib.loads(line)
		for _, resource in pylib.get(packet.result, "resourceSpans") or {} do
			for _, scope in pylib.get(resource, "scopeSpans") or {} do
				for _, span in pylib.get(scope, "spans") or {} do
					local tags = {}
					for _, item in pylib.get(span, "attributes") or {} do
						local first = pylib.keys(item.value)[1]
						table.insert(tags, { key = item.key, value = if first then item.value[first] else pylib.null })
					end
					local trace = byTrace[span.traceId]
					if not trace then
						trace = { spanOrder = {}, spans = {} }
						byTrace[span.traceId] = trace
						table.insert(order, span.traceId)
					end
					if trace.spans[span.spanId] == nil then
						table.insert(trace.spanOrder, span.spanId)
					end
					trace.spans[span.spanId] = {
						operationName = span.name,
						tags = tags,
						start_ns = tonumber(digitsOf(span.startTimeUnixNano)),
						start_us = micros(span.startTimeUnixNano),
						span_id = span.spanId,
						parent_id = pylib.get(span, "parentSpanId") or "",
						duration = microsBetween(span.startTimeUnixNano, span.endTimeUnixNano),
					}
				end
			end
		end
	end
	local traces = {}
	for _, traceId in order do
		local trace = byTrace[traceId]
		local spans = {}
		for _, spanId in trace.spanOrder do
			table.insert(spans, trace.spans[spanId])
		end
		table.insert(traces, { traceID = traceId, spans = spans })
	end
	return traces
end

local ROOTS = { ["app.request"] = true, ["cli.run"] = true }

--- A stable sort (Python's sorted); `before(a, b)` is the strict "a goes first" order.
local function stableSort(list, before)
	local indexed = {}
	for i, v in list do
		indexed[i] = { v, i }
	end
	table.sort(indexed, function(a, b)
		if before(a[1], b[1]) then
			return true
		elseif before(b[1], a[1]) then
			return false
		end
		return a[2] < b[2]
	end)
	local out = {}
	for i, entry in indexed do
		out[i] = entry[1]
	end
	return out
end

local function tagMap(tags)
	local map = {}
	for _, tag in tags do
		map[tag.key] = tag.value
	end
	return map
end

--- The value of the first tag of `keys` present, in tag order, or the default.
local function firstTag(tags, keys: { string }, default)
	for _, tag in tags do
		if table.find(keys, tag.key) then
			return tag.value
		end
	end
	return default
end

--- Give each retained request or CLI run a timeline track, selecting the slowest first.
function report.write_timeline(folder: string, traces)
	local function rootDuration(trace): number
		local best = 0
		for _, s in trace.spans do
			if ROOTS[s.operationName] and s.duration > best then
				best = s.duration
			end
		end
		return best
	end

	local events = {}
	local ranked = stableSort(traces, function(a, b)
		return rootDuration(a) > rootDuration(b)
	end)
	for lane = 1, math.min(15, #ranked) do
		local trace = ranked[lane]
		local spans = stableSort(trace.spans, function(a, b)
			if a.start_ns ~= b.start_ns then
				return a.start_ns < b.start_ns
			end
			return -a.duration < -b.duration
		end)
		local root
		for _, s in spans do
			if ROOTS[s.operationName] then
				root = s
				break
			end
		end
		if root == nil then
			continue
		end
		local app = firstTag(root.tags, { "app", "mode" }, "?")
		table.insert(events, pylib.ordered({
			pid = 1, tid = lane, ph = "M", name = "thread_name",
			args = { name = `{tostring(app)} {trace.traceID}` },
		}, { "pid", "tid", "ph", "name", "args" }))
		for _, span in spans do
			local fields = tagMap(span.tags)
			local fieldKeys = {}
			for _, tag in span.tags do
				if not table.find(fieldKeys, tag.key) then
					table.insert(fieldKeys, tag.key)
				end
			end
			local args = table.clone(fields)
			args.trace_id = trace.traceID
			args.span_id = span.span_id
			args.parent_id = span.parent_id
			table.insert(fieldKeys, "trace_id")
			table.insert(fieldKeys, "span_id")
			table.insert(fieldKeys, "parent_id")
			table.insert(events, pylib.ordered({
				pid = 1, tid = lane, ph = "X", name = span.operationName, cat = fields.target or "",
				ts = pylib.float(span.start_us), dur = pylib.float(span.duration),
				args = pylib.ordered(args, fieldKeys),
			}, { "pid", "tid", "ph", "name", "cat", "ts", "dur", "args" }))
		end
	end
	pylib.write(
		pylib.join(folder, "timeline.json"),
		pylib.dumps({ traceEvents = pylib.array(events) }, { compact = true })
	)
end

function report.percentile(values: { number }, fraction: number): number
	local sorted = table.clone(values)
	table.sort(sorted)
	return sorted[math.ceil(#values * fraction)]
end

local function statusText(value): string
	if type(value) == "number" then
		return pylib.numberRepr(value)
	end
	return tostring(value)
end

local function present(map, key): boolean
	return map[key] ~= nil
end

function report.summarize(traces): string
	local phases, phaseOrder = {}, {}
	local requests = {}
	local applications, appOrder = {}, {}
	local cli_runs = {}
	for _, trace in traces do
		local root, wait, handler_active = nil, nil, nil
		local children = {}
		for _, span in trace.spans do
			local tags = tagMap(span.tags)
			local phase = span.operationName
			if phase == "bridge.call" then
				phase = `{tostring(tags.module or "?")}.{tostring(tags["function"] or "?")}`
			end
			local wall_ms = span.duration / 1000
			local busy_ms = if present(tags, "busy_ns") then intOf(tags.busy_ns) / 1e6 else nil
			if phases[phase] == nil then
				phases[phase] = {}
				table.insert(phaseOrder, phase)
			end
			table.insert(phases[phase], { wall_ms, busy_ms })
			if phase == "app.request" then
				root = { wall_ms, tags.app or "?", if present(tags, "http.response.status_code") then tags["http.response.status_code"] else "unfinished" }
				wait = if present(tags, "vm.turn_wait_us") then intOf(tags["vm.turn_wait_us"]) / 1000 else nil
				if applications[root[2]] == nil then
					applications[root[2]] = {}
					table.insert(appOrder, root[2])
				end
				table.insert(applications[root[2]], { wall_ms, statusText(root[3]), wait })
			elseif phase == "cli.run" then
				table.insert(cli_runs, {
					wall_ms, tags.mode or "?", if present(tags, "process.exit.code") then tags["process.exit.code"] else "?", trace.traceID,
				})
			elseif phase == "vm.handler" then
				handler_active = busy_ms
			elseif phase ~= "http.fetch" then
				table.insert(children, { wall_ms, phase })
			end
		end
		if root then
			local longest = { 0, "none" }
			for _, child in children do
				if child[1] > longest[1] or (child[1] == longest[1] and child[2] > longest[2]) then
					longest = child
				end
			end
			table.insert(requests, { root[1], root[2], root[3], trace.traceID, wait, handler_active, longest })
		end
	end
	if #requests == 0 and #cli_runs == 0 then
		fail("No app.request or cli.run spans returned. Check the runtime, collector and service name.")
	end
	local title = if #requests > 0 then "NeoCloud diagnostic capture" else "neoc diagnostic capture"
	local counts = {}
	for _, entry in { { #requests, "request" }, { #cli_runs, "CLI run" } } do
		if entry[1] > 0 then
			table.insert(counts, `{entry[1]} retained {entry[2]}{if entry[1] ~= 1 then "s" else ""}`)
		end
	end
	local result = {
		`# {title}`, "", table.concat(counts, ", ") .. " in the export. Percentiles describe this sampled capture.",
		"", "| Phase | Spans | Wall p95 (ms) | Active poll p95 (ms) |", "|---|---:|---:|---:|",
	}
	local names = table.clone(phaseOrder)
	table.sort(names)
	for _, phase in names do
		local samples = phases[phase]
		local busy, walls = {}, {}
		for _, sample in samples do
			table.insert(walls, sample[1])
			if sample[2] ~= nil then
				table.insert(busy, sample[2])
			end
		end
		local time = if #busy > 0 then pylib.fixed(report.percentile(busy, 0.95), 3) else "—"
		table.insert(result, `| {phase} | {#samples} | {pylib.fixed(report.percentile(walls, 0.95), 3)} | {time} |`)
	end
	if #cli_runs > 0 then
		for _, line in { "", "## Slowest retained CLI runs", "", "| Mode | Exit code | Wall (ms) | Trace |", "|---|---:|---:|---|" } do
			table.insert(result, line)
		end
		-- sorted(cli_runs, reverse=True)[:15]
		local sorted = stableSort(cli_runs, function(a, b)
			if a[1] ~= b[1] then
				return a[1] > b[1]
			end
			if tostring(a[2]) ~= tostring(b[2]) then
				return tostring(a[2]) > tostring(b[2])
			end
			if tostring(a[3]) ~= tostring(b[3]) then
				return tostring(a[3]) > tostring(b[3])
			end
			return a[4] > b[4]
		end)
		for i = 1, math.min(15, #sorted) do
			local wall, mode, code, trace_id = table.unpack(sorted[i])
			table.insert(result, `| {tostring(mode)} | {statusText(code)} | {pylib.fixed(wall, 3)} | [view trace](http://127.0.0.1:16686/trace/{trace_id}) |`)
		end
	end
	if #requests == 0 then
		return table.concat(result, "\n") .. "\n"
	end
	for _, line in {
		"", "## Retained requests by app", "",
		"| App | Requests | HTTP 5xx | Wall p95 (ms) | Concurrent VM turn wait p95 (ms) |", "|---|---:|---:|---:|---:|",
	} do
		table.insert(result, line)
	end
	local apps = table.clone(appOrder)
	table.sort(apps, function(a, b)
		return tostring(a) < tostring(b)
	end)
	for _, app in apps do
		local rows = applications[app]
		local waits, walls, errors = {}, {}, 0
		for _, row in rows do
			table.insert(walls, row[1])
			if row[3] ~= nil then
				table.insert(waits, row[3])
			end
			if pylib.startsWith(row[2], "5") then
				errors += 1
			end
		end
		local wait_p95 = if #waits > 0 then pylib.fixed(report.percentile(waits, 0.95), 3) else "—"
		table.insert(result, `| {tostring(app)} | {#rows} | {errors} | {pylib.fixed(report.percentile(walls, 0.95), 3)} | {wait_p95} |`)
	end
	for _, line in {
		"", "## Slowest retained requests", "",
		"| App | Status | Wall (ms) | VM turn wait (ms) | Handler active (ms) | Longest detailed span | Trace |",
		"|---|---:|---:|---:|---:|---|---|",
	} do
		table.insert(result, line)
	end
	local slowest = stableSort(requests, function(a, b)
		return -a[1] < -b[1]
	end)
	for i = 1, math.min(15, #slowest) do
		local wall, app, status, trace_id, wait, active, longest = table.unpack(slowest[i])
		local wait_ms = if wait == nil then "—" else pylib.fixed(wait, 3)
		local active_ms = if active == nil then "—" else pylib.fixed(active, 3)
		table.insert(result,
			`| {tostring(app)} | {statusText(status)} | {pylib.fixed(wall, 3)} | {wait_ms} | {active_ms} | {longest[2]} ({pylib.fixed(longest[1], 3)} ms) | `
				.. `[{trace_id}](http://127.0.0.1:16686/trace/{trace_id}) |`)
	end
	return table.concat(result, "\n") .. "\n"
end

function report.cgroup_report(folder: string): string
	local lines = {}
	local befores = pylib.glob(folder, "*.before.cgroup")
	for _, name in befores do
		local trial = string.sub(name, 1, -#".before.cgroup" - 1)
		local after = pylib.join(folder, trial .. ".after.cgroup")
		if not pylib.exists(after) then
			continue
		end
		local function cpu(path: string)
			local text = pylib.read(path)
			local _, stop = string.find(text, "[cpu.stat]\n", 1, true)
			local stat = string.sub(text, stop + 1)
			local bracket = string.find(stat, "[", 1, true)
			if bracket then
				stat = string.sub(stat, 1, bracket - 1)
			end
			local values = {}
			for row in string.gmatch(stat, "[^\n]+") do
				local key, value = string.match(row, "^(%S+)%s+(%S+)$")
				if key then
					values[key] = tonumber(value)
				end
			end
			return values
		end
		local old, new = cpu(pylib.join(folder, name)), cpu(after)
		local function delta(key: string): number
			return new[key] - old[key]
		end
		table.insert(lines, `| {trial} | {pylib.fixed(delta("usage_usec") / 1e6, 3)} | {pylib.numberRepr(delta("nr_throttled"))} | `
			.. `{pylib.fixed(delta("throttled_usec") / 1e6, 3)} |`)
	end
	if #lines == 0 then
		return ""
	end
	local out = { "", "## Runtime cgroup deltas", "", "| Trial | CPU seconds | Throttled periods | Throttled seconds |", "|---|---:|---:|---:|" }
	for _, line in lines do
		table.insert(out, line)
	end
	table.insert(out, "")
	return table.concat(out, "\n")
end

function report.main(argv: { string }): number
	local args = pylib.parseArgs(argv, {
		{ name = "folder" },
		{ name = "service", required = false },
		{ name = "start", required = false },
	})
	if (args.service ~= nil) ~= (args.start ~= nil) then
		error({ usage = "supply both a service and a start time to export from Jaeger" })
	end
	local traces = if args.service then report.export(args.folder, args.service, args.start) else report.read_traces(args.folder)
	report.write_timeline(args.folder, traces)
	pylib.write(pylib.join(args.folder, "diagnostics.md"), report.summarize(traces) .. report.cgroup_report(args.folder))
	return 0
end

if pylib.isMain("report.luau") then
	pylib.exit(report.main)
end

return report

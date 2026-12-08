--!nonstrict
-- Time validated Luau and OpenResty workloads inside matched Linux containers.
--
--   scripts/lute.sh run crates/neoc/benchmarks/openresty/paired.luau inventory [--out FILE]
--   scripts/lute.sh run crates/neoc/benchmarks/openresty/paired.luau table REFERENCE --out CSV
--   scripts/lute.sh run crates/neoc/benchmarks/openresty/paired.luau run --neoc-image I --resty-image I --profile P ... --out FILE
--   scripts/lute.sh run crates/neoc/benchmarks/openresty/paired.luau check CURRENT BASELINE [--tolerance 0.15]
--
-- Lute v1.0.0's `process.run` has no timeout, so the 120 s limit Python put on each `docker exec` is gone.

local process = require("@lute/process")
local pylib = require("../lib/pylib")
local ratio_gate = require("./ratio_gate")

local HERE = pylib.dirname(pylib.resolve((debug.info(1, "s"))))
local ROOT = pylib.parent(HERE, 4)
local SIDES = { "neoc", "openresty" }
local MAX_CALLS = 250000
local MANIFEST = HERE .. "/module_cases.json"

local paired = {}
paired.HERE = HERE
paired.SIDES = SIDES

local function sha(data: string): string
	return pylib.sha256(data)
end
paired.sha = sha

local function shell(args: { string }, cwd: string?): string
	return pylib.output(args, { cwd = cwd })
end

local function is_str(value): boolean
	return type(value) == "string"
end

function paired.validate_comparator(name: string, comparator)
	for _, field in { "provider", "api", "source", "limits" } do
		local value = comparator[field]
		if not is_str(value) or pylib.strip(value) == "" then
			error(`{name}: missing comparator {field}`, 0)
		end
	end
	if not pylib.startsWith(comparator.source, "https://") then
		error(`{name}: cite the upstream API or researched alternative`, 0)
	end
	if not pylib.contains({ "native", "module", "unmatched" }, comparator.kind) then
		error(`{name}: unknown comparator kind`, 0)
	end
	if not pylib.contains({ "matched", "partial", "unmatched" }, comparator.parity) then
		error(`{name}: unknown feature verdict`, 0)
	end
	if type(comparator.timed) ~= "boolean" or (comparator.timed and (comparator.kind == "unmatched" or comparator.parity == "unmatched")) then
		error(`{name}: an unmatched operation cannot establish performance parity`, 0)
	end
end

function paired.sides(row)
	return if row.comparator.timed then SIDES else { "neoc" }
end

function paired.cases()
	local manifest = pylib.readJson(MANIFEST)
	local rows = manifest.cases
	local ids = {}
	for _, r in rows do
		ids[r.id] = true
	end
	local count = 0
	for _ in ids do
		count += 1
	end
	if #rows == 0 or count ~= #rows then
		error("empty matrix or duplicate workload id", 0)
	end
	for _, row in rows do
		if not pylib.startsWith(row.id, row.module .. "/") then
			error(row.id, 0)
		end
		paired.validate_comparator(row.id, pylib.get(row, "comparator") or pylib.ordered({}))
		for _, side in paired.sides(row) do
			local source = HERE .. "/" .. row[side].fixture
			if not pylib.isFile(source) or row[side].case == "" then
				error(`Invalid {side} workload: {row.id}`, 0)
			end
		end
	end
	return manifest
end

function paired.inventory(matrix)
	local registered = {}
	local run = pylib.output({ process.execPath(), "run", pylib.parent(HERE, 1) .. "/modules/run.luau", "list" })
	for _, line in pylib.splitlines(run) do
		registered[string.match(line, "%S+")] = true
	end
	local covered, paired_modules, gaps = {}, {}, {}
	for _, row in matrix.cases do
		covered[row.module] = true
		if row.comparator.timed then
			paired_modules[row.module] = true
		end
	end
	for _, row in matrix.gaps do
		gaps[row.module] = true
	end
	local ambiguous, differs = {}, {}
	for m in covered do
		if gaps[m] then
			table.insert(ambiguous, m)
		end
	end
	for m in registered do
		if not covered[m] and not gaps[m] then
			table.insert(differs, m)
		end
	end
	for m in covered do
		if not registered[m] then
			table.insert(differs, m)
		end
	end
	for m in gaps do
		if not registered[m] then
			table.insert(differs, m)
		end
	end
	if #ambiguous > 0 or #differs > 0 then
		table.sort(ambiguous)
		table.sort(differs)
		error(`inventory differs from registrations: {pylib.dumps(differs):gsub('"', "'")}, ambiguous: {pylib.dumps(ambiguous):gsub('"', "'")}`, 0)
	end
	local workloads, neoc_only = pylib.array(), pylib.array()
	for _, r in matrix.cases do
		table.insert(if r.comparator.timed then workloads else neoc_only, r.id)
	end
	return pylib.ordered({
		registered_modules = pylib.array(pylib.sortedKeys(registered)),
		paired_modules = pylib.array(pylib.sortedKeys(paired_modules)),
		workloads = workloads,
		neoc_only = neoc_only,
		gaps = matrix.gaps,
	}, { "registered_modules", "paired_modules", "workloads", "neoc_only", "gaps" })
end

local function positive_int(value): boolean
	return type(value) == "number" and pylib.isInt(value) and value > 0
end

function paired.bad_report(report)
	local rounds = pylib.get(report, "rounds") or 0
	if
		report.schema ~= 1
		or (type(report.errors) == "table" and next(report.errors) ~= nil)
		or type(report.cases) ~= "table"
		or not (next(report.cases) ~= nil or (type(report.neoc_only) == "table" and next(report.neoc_only) ~= nil))
		or not (type(report.runner) == "table" and next(report.runner) ~= nil)
		or not (type(report.control) == "table" and next(report.control) ~= nil)
		or rounds < 3
	then
		return "incomplete measurements or invalid profile"
	end
	for _, name in pylib.keys(report.cases) do
		local row = report.cases[name]
		local pairs_ = row.pairs
		if #pairs_ ~= report.rounds or not is_str(row.fixture) or row.fixture == "" then
			return `{name}: missing measurements`
		end
		for i, sample in pairs_ do
			local bad = sample.first ~= SIDES[(i - 1) % 2 + 1]
			for _, k in { "iterations", "neoc_ns", "openresty_ns" } do
				if not positive_int(sample[k]) then
					bad = true
				end
			end
			if bad then
				return `{name}: invalid pair`
			end
		end
	end
	for _, name in pylib.keys(pylib.get(report, "neoc_only") or {}) do
		local row = report.neoc_only[name]
		if report.cases[name] ~= nil or not is_str(row.fixture) or row.fixture == "" or #row.samples ~= report.rounds then
			return `{name}: invalid standalone samples`
		end
		for _, sample in row.samples do
			for _, k in { "iterations", "neoc_ns" } do
				if not positive_int(sample[k]) then
					return `{name}: invalid standalone timing`
				end
			end
		end
	end
	return nil
end

function paired.metrics(row)
	local neoc, resty, ratio = {}, {}, {}
	for _, p in row.pairs do
		table.insert(neoc, p.neoc_ns / p.iterations)
		table.insert(resty, p.openresty_ns / p.iterations)
		table.insert(ratio, p.neoc_ns / p.openresty_ns)
	end
	return {
		neoc_ns_per_call = pylib.median(neoc),
		openresty_ns_per_call = pylib.median(resty),
		paired_cost_ratio = pylib.median(ratio),
	}
end

function paired.build_inputs()
	-- These files define installed dependencies, fixture data and external services.
	local names = { "Dockerfile.openresty", "openresty-rocks.txt", "generate_inputs.py", "compose.yaml", "upstream.py" }
	local inputs = {}
	for _, name in names do
		inputs[name] = sha(pylib.read(HERE .. "/" .. name))
	end
	return pylib.ordered(inputs, names)
end

local COMMON = [[

local function measure()
    local found
    for _, row in ipairs(rows) do
        if row[1] == case_name then
            assert(not found, "duplicate case " .. case_name)
            found = row
        end
    end
    assert(found, "missing case " .. case_name)
    local run, expected = found[2], found[3]
    for i = 1, 8 do assert(run() == expected, case_name) end
    local last
    local start = begin_time()
    for i = 1, iterations do last = run() end
    local elapsed = elapsed_ns(start)
    assert(last == expected, case_name)
    print(string.format("BENCH_NS %.0f", elapsed))
end
local ok, reason = pcall(measure)
if cleanup then cleanup() end
assert(ok, reason)
]]

local TIMERS = {
	neoc = [==[

local iterations = assert(tonumber(_NEOC_ARGS[1]))
local time = require("@neoc/time")
local begin_time = time.now
local function elapsed_ns(start) return start:elapsed():as_nanos() end
]==],
	openresty = [==[

local iterations = assert(tonumber(arg[1]))
local ffi = require("ffi")
ffi.cdef[[struct bench_ts { long sec; long nsec; }; int clock_gettime(int, struct bench_ts *);]]
local t = ffi.new("struct bench_ts[1]")
local function begin_time()
    assert(ffi.C.clock_gettime(1, t) == 0)
    return tonumber(t[0].sec) * 1e9 + tonumber(t[0].nsec)
end
local function elapsed_ns(start) return begin_time() - start end
]==],
}

function paired.driver(row, side: string): string
	local entry = row[side]
	local source = pylib.read(HERE .. "/" .. entry.fixture)
	return "local function fixture()\n"
		.. source
		.. "\nend\nlocal rows, cleanup = fixture()\n"
		.. "local case_name = "
		.. pylib.dumps(entry.case)
		.. "\n"
		.. TIMERS[side]
		.. COMMON
end

function paired.fixture_id(case, files)
	if files == nil then
		files = {}
		for _, side in paired.sides(case) do
			files[side] = { if side == "neoc" then "bench.luau" else "bench.lua", sha(paired.driver(case, side)) }
		end
	end
	-- Explanatory prose does not change an executed fixture.
	local execution = {}
	for k, v in case do
		if k ~= "comparator" then
			execution[k] = v
		end
	end
	return sha(pylib.dumps({ execution, files }, { sortKeys = true }))
end

function paired.assess(comparator, result, fixture, compatible)
	if not comparator.timed then
		return "no comparable timing", {}
	end
	if not compatible or result == nil or result == pylib.null or result.fixture ~= fixture then
		return "pending calibration", {}
	end
	local values = paired.metrics(result)
	local ratio = values.paired_cost_ratio
	if ratio < 0.85 then
		return "neoc faster", values
	end
	if ratio > 1.15 then
		return "neoc slower", values
	end
	return "within 15%", values
end

function paired.standby_cost(row)
	local costs = {}
	for _, s in row.samples do
		table.insert(costs, s.neoc_ns / s.iterations)
	end
	return pylib.median(costs)
end

--- csv.writer(lineterminator="\n") for one row: fields are quoted when they hold a comma, quote or line break.
local function csv_row(fields): string
	local out = {}
	for _, field in fields do
		local text = field
		if string.find(text, '[,"\r\n]') then
			text = '"' .. string.gsub(text, '"', '""') .. '"'
		end
		table.insert(out, text)
	end
	return table.concat(out, ",") .. "\n"
end

local function rounded(x: number): string
	return pylib.floatRepr(pylib.round(x, 3))
end

function paired.write_table(reference: string, out: string)
	local report = pylib.readJson(reference)
	local err = paired.bad_report(report)
	if err then
		error(err, 0)
	end
	local compatible = pylib.equal(pylib.get(report.control, "inputs"), paired.build_inputs())
	local text = {
		csv_row({
			"library",
			"workload",
			"feature parity",
			"comparison scope",
			"provider kind",
			"OpenResty provider or researched alternative",
			"API",
			"upstream source",
			"performance parity",
			"paired trials",
			"neoc ns per call",
			"OpenResty ns per call",
			"paired cost ratio (neoc/OpenResty)",
			"dependency",
			"measurement source",
		}),
	}
	local neoc_only_all = pylib.get(report, "neoc_only") or {}
	for _, case in paired.cases().cases do
		local name = case.id
		local comparator = case.comparator
		local fixture = paired.fixture_id(case)
		local result = pylib.get(report.cases, name)
		local status, values = paired.assess(comparator, result, fixture, compatible)
		local neoc_only = pylib.get(neoc_only_all, name)
		local has_values = next(values) ~= nil
		local solo = neoc_only ~= nil and compatible and neoc_only.fixture == fixture
		local neo = nil
		if solo then
			neo = paired.standby_cost(neoc_only)
		else
			neo = values.neoc_ns_per_call
		end
		table.insert(
			text,
			csv_row({
				case.module,
				name,
				comparator.parity,
				comparator.limits,
				comparator.kind,
				comparator.provider,
				comparator.api,
				comparator.source,
				status,
				tostring(if has_values then #result.pairs else 0),
				if neo ~= nil then rounded(neo) else "",
				if has_values then rounded(values.openresty_ns_per_call) else "",
				if has_values then rounded(values.paired_cost_ratio) else "",
				pylib.get(case, "dependency") or "",
				if has_values or solo then report.source else "",
			})
		)
	end
	pylib.write(out, table.concat(text))
end

--- Label each paired module workload's neoc/OpenResty ratio (see ratio_gate). No story criterion names a module
--- workload yet, so none can fail the lane: they are reported until the internal-module rollout adds criteria. The
--- self-baseline comparison in grade() stays report-only.
function paired.ratio_check(report)
	local ratios, order = {}, {}
	for _, name in pylib.keys(report.cases) do
		ratios[name] = paired.metrics(report.cases[name]).paired_cost_ratio
		table.insert(order, name)
	end
	return ratio_gate.grade_ratios(pylib.ordered(ratios, order), nil, {})
end

function paired.grade(current, previous, tolerance)
	tolerance = tolerance or 0.15
	for _, report in { current, previous } do
		local problem = paired.bad_report(report)
		if problem then
			return { problem }
		end
	end
	for _, key in { "schema", "runner", "control", "rounds", "topology_profile" } do
		if not pylib.equal(pylib.get(current, key), pylib.get(previous, key)) then
			return { `incompatible {key}` }
		end
	end
	local function same_keys(a, b): boolean
		for k in a do
			if b[k] == nil then
				return false
			end
		end
		for k in b do
			if a[k] == nil then
				return false
			end
		end
		return true
	end
	if not same_keys(current.cases, previous.cases) then
		return { "case set changed; calibrate the new matrix" }
	end
	local failures = {}
	for _, name in pylib.keys(current.cases) do
		local row = current.cases[name]
		local old = previous.cases[name]
		if row.fixture ~= old.fixture then
			table.insert(failures, `{name}: changed workload`)
		else
			local now, before = paired.metrics(row), paired.metrics(old)
			for _, key in { "neoc_ns_per_call", "paired_cost_ratio" } do
				local change = now[key] / before[key] - 1
				if change > tolerance then
					table.insert(failures, `{name}: {key} increased {pylib.percent(change, 1)}`)
				end
			end
			local drift = now.openresty_ns_per_call / before.openresty_ns_per_call - 1
			if math.abs(drift) > tolerance then
				table.insert(failures, `{name}: OpenResty control moved {pylib.signedPercent(drift, 1)}; investigate runner variance`)
			end
		end
	end
	local current_solo, previous_solo = pylib.get(current, "neoc_only") or {}, pylib.get(previous, "neoc_only") or {}
	if not same_keys(current_solo, previous_solo) then
		table.insert(failures, "standalone case set changed; calibrate the new matrix")
		return failures
	end
	for _, name in pylib.keys(current_solo) do
		local row = current_solo[name]
		local old = previous_solo[name]
		if row.fixture ~= old.fixture then
			table.insert(failures, `{name}: changed standalone workload`)
		elseif paired.standby_cost(row) > paired.standby_cost(old) * (1 + tolerance) then
			table.insert(failures, `{name}: standalone neoc cost exceeded tolerance`)
		end
	end
	return failures
end

local function put(t, key, value)
	local mt = getmetatable(t)
	if mt and mt.__order and t[key] == nil then
		table.insert(mt.__order, key)
	end
	t[key] = value
end

local function containers(neoc_image, resty_image, work, cpus, network, environment, body)
	local ids = {}
	local ok, result = pcall(function()
		local original = shell({ "docker", "create", neoc_image })
		table.insert(ids, original)
		shell({ "docker", "cp", original .. ":/usr/local/bin/neoc", work .. "/neoc" })
		local binary_sha = sha(pylib.read(work .. "/neoc"))
		local engines = {}
		for _, side in SIDES do
			local options = {
				"--cpus=2",
				"--cpuset-cpus=" .. cpus,
				"--memory=2g",
				"--memory-swap=2g",
				"--workdir=/tmp",
				"--entrypoint=/bin/sleep",
			}
			if network then
				table.insert(options, "--network")
				table.insert(options, network)
			end
			for _, var in environment do
				table.insert(options, "--env")
				table.insert(options, var)
			end
			local argv = { "docker", "run", "-d" }
			for _, o in options do
				table.insert(argv, o)
			end
			table.insert(argv, resty_image)
			table.insert(argv, "infinity")
			local cid = shell(argv)
			table.insert(ids, cid)
			engines[side] = cid
		end
		shell({ "docker", "cp", work .. "/neoc", engines.neoc .. ":/tmp/neoc" })
		return body(engines, binary_sha)
	end)
	for i = #ids, 1, -1 do
		pylib.run({ "docker", "rm", "-f", ids[i] })
	end
	if not ok then
		error(result, 0)
	end
	return result
end

local function rotate_unique(list)
	local seen, out = {}, {}
	for _, v in list do
		if not seen[v] then
			seen[v] = true
			table.insert(out, v)
		end
	end
	return out
end

local function record(args)
	local matrix = paired.cases()
	local rows = {}
	local known = {}
	for _, r in matrix.cases do
		known[r.id] = true
		if #args.case == 0 or pylib.contains(args.case, r.id) then
			table.insert(rows, r)
		end
	end
	local unknown = false
	for _, c in args.case do
		if not known[c] or not pylib.contains(
			(function()
				local ids = {}
				for _, r in rows do
					table.insert(ids, r.id)
				end
				return ids
			end)(),
			c
		) then
			unknown = true
		end
	end
	if #rows == 0 or unknown then
		error("unknown case selection", 0)
	end
	if pylib.exists(args.out) then
		error("choose a fresh output file", 0)
	end
	pylib.mkdirs(pylib.dirname(pylib.resolve(args.out)))
	local report
	local function save()
		local tmp = args.out .. ".tmp"
		pylib.write(tmp, pylib.dumps(report, { indent = 2 }) .. "\n")
		pylib.run({ "mv", "-f", tmp, args.out })
	end
	pylib.withTempDir(function(work)
		containers(args.neoc_image, args.resty_image, work, args.cpus, args.network, args.env, function(ids, digest)
			local function inside(side, ...)
				local argv = { "docker", "exec", ids[side], ... }
				return shell(argv)
			end
			local resty = "/usr/local/openresty/bin/resty"
			local software = inside("openresty", "sh", "-ec", "openresty -V 2>&1; dpkg-query -W; if command -v luarocks >/dev/null; then luarocks list --porcelain; fi")
			local profile = pylib.ordered({
				profile = args.profile,
				arch = inside("neoc", "uname", "-m"),
				cpu_model = inside("neoc", "sh", "-c", "awk -F': ' '/model name|Processor|CPU part/{print $2;exit}' /proc/cpuinfo"),
				cpuset = args.cpus,
				cpu_limit = 2,
				memory_bytes = 2147483648,
			}, { "profile", "arch", "cpu_model", "cpuset", "cpu_limit", "memory_bytes" })
			local topology = pylib.loads(pylib.env("NEOC_BENCH_TOPOLOGY") or "{}")
			local services = {}
			for _, k in pylib.keys(pylib.get(topology, "services") or {}) do
				local spec = topology.services[k]
				local kept = {}
				local order = {}
				for _, f in pylib.keys(spec) do
					if f ~= "image_id" then
						kept[f] = spec[f]
						table.insert(order, f)
					end
				end
				services[k] = pylib.ordered(kept, order)
			end
			local function envv(name)
				return pylib.env(name) or pylib.null
			end
			report = pylib.ordered({
				schema = 1,
				runner = profile,
				control = pylib.ordered({
					software_sha256 = sha(software),
					recipe_sha256 = sha(pylib.read(HERE .. "/Dockerfile.openresty")),
					inputs = paired.build_inputs(),
				}, { "software_sha256", "recipe_sha256", "inputs" }),
				source = shell({ "git", "rev-parse", "HEAD" }, ROOT),
				rounds = args.rounds,
				topology = topology,
				topology_profile = pylib.ordered({
					files = pylib.get(topology, "files") or {},
					services = pylib.ordered(services, pylib.keys(pylib.get(topology, "services") or {})),
				}, { "files", "services" }),
				run_id = envv("GITHUB_RUN_ID"),
				attempt = envv("GITHUB_RUN_ATTEMPT"),
				repository = envv("GITHUB_REPOSITORY"),
				runner_image = envv("ImageVersion"),
				neoc_binary_sha256 = digest,
				openresty_image_id = shell({ "docker", "image", "inspect", "--format", "{{.Id}}", args.resty_image }),
				gaps = matrix.gaps,
				cases = pylib.ordered({}),
				neoc_only = pylib.ordered({}),
				errors = pylib.ordered({}),
			}, {
				"schema", "runner", "control", "source", "rounds", "topology", "topology_profile", "run_id", "attempt",
				"repository", "runner_image", "neoc_binary_sha256", "openresty_image_id", "gaps", "cases", "neoc_only", "errors",
			})
			save()
			for _, row in rows do
				local name = row.id
				local ok, err = pcall(function()
					local files = {}
					local engines = paired.sides(row)
					for _, side in engines do
						local data = paired.driver(row, side)
						local fname = if side == "neoc" then "bench.luau" else "bench.lua"
						pylib.write(work .. "/" .. fname, data)
						files[side] = { fname, sha(data) }
						shell({ "docker", "cp", work .. "/" .. fname, ids[side] .. ":/tmp/" .. fname })
					end
					local grant_list = { row.module, "@neoc/time" }
					for _, g in pylib.get(row.neoc, "grants") or {} do
						table.insert(grant_list, g)
					end
					local grants = table.concat(rotate_unique(grant_list), ",")
					local resty_flags = {}
					if pylib.get(row, "worker_thread_pool") then
						resty_flags = { "--main-conf", "thread_pool bench threads=2;" }
					end
					local function sample(side, iterations)
						local cmd
						if side == "neoc" then
							cmd = { "/tmp/neoc", "run", "--no-prompt", "--allow", grants, files[side][1] }
						else
							cmd = { resty }
							for _, f in resty_flags do
								table.insert(cmd, f)
							end
							table.insert(cmd, files[side][1])
						end
						local argv = { "docker", "exec", ids[side] }
						for _, c in cmd do
							table.insert(argv, c)
						end
						table.insert(argv, tostring(iterations))
						local p = pylib.run(argv)
						local timings = {}
						for line in string.gmatch(p.stdout, "[^\n]+") do
							local n = string.match(line, "^BENCH_NS (%d+)$")
							if n then
								table.insert(timings, n)
							end
						end
						if p.code ~= 0 or #timings ~= 1 or string.find(p.stderr, " panicked at ", 1, true) then
							error(`{side} exit {p.code}: {string.sub(p.stderr, -1600)}`, 0)
						end
						local marker = pylib.get(row, "stderr_marker")
						if marker then
							local _, count = string.gsub(p.stderr, (string.gsub(marker, "%p", "%%%0")), "")
							if count ~= iterations + 8 then
								error(`{side}: missing emitted events`, 0)
							end
						end
						local elapsed = tonumber(timings[1])
						if elapsed < 1 then
							error(`{side}: timer produced a zero-length sample`, 0)
						end
						return elapsed
					end
					local limit = pylib.get(row, "max_iterations") or MAX_CALLS
					local count = 1
					while true do
						local times = {}
						for _, side in engines do
							table.insert(times, sample(side, count))
						end
						local lo, hi = math.min(table.unpack(times)), math.max(table.unpack(times))
						if hi >= 3000000 or count >= limit then
							count = math.max(1, math.min(limit, pylib.roundInt(count * math.min(40000000 / lo, 200000000 / hi))))
							break
						end
						count = math.min(limit, count * 16)
					end
					local pairs_ = pylib.array()
					for i = 0, args.rounds - 1 do
						local order = if i % 2 == 0 then engines else { engines[#engines], engines[1] }
						if #engines == 1 then
							order = engines
						end
						local pair = pylib.ordered({ first = order[1], iterations = count }, { "first", "iterations" })
						for _, side in order do
							put(pair, side .. "_ns", sample(side, count))
						end
						table.insert(pairs_, pair)
					end
					local identity = paired.fixture_id(row, files)
					if row.comparator.timed then
						put(report.cases, name, pylib.ordered({ fixture = identity, pairs = pairs_ }, { "fixture", "pairs" }))
						print(name, pylib.dumps(paired.metrics(report.cases[name])))
					else
						put(report.neoc_only, name, pylib.ordered({ fixture = identity, samples = pairs_ }, { "fixture", "samples" }))
						print(name, "standalone neoc ns/call", pylib.numberRepr(paired.standby_cost(report.neoc_only[name])))
					end
				end)
				if not ok then
					-- Only publish diagnostics from these controlled public test fixtures.
					put(report.errors, name, tostring(err))
					print(name, tostring(err))
				end
				save()
			end
		end)
	end)
	return if paired.bad_report(report) then 1 else 0
end

local function usage(message: string)
	error({ usage = message }, 0)
end

local function main(argv: { string }): number
	local action = argv[1]
	local rest = { table.unpack(argv, 2) }
	if action == "table" then
		local args = pylib.parseArgs(rest, { { name = "reference" }, { name = "--out", required = true } })
		paired.write_table(args.reference, args.out)
		return 0
	elseif action == "inventory" then
		local args = pylib.parseArgs(rest, { { name = "--out" } })
		local summary = paired.inventory(paired.cases())
		if args.out then
			pylib.write(args.out, pylib.dumps(summary, { indent = 2 }) .. "\n")
		end
		print(
			`{#summary.paired_modules}/{#summary.registered_modules} modules have paired cases; `
				.. `{#summary.workloads} paired workloads; {#summary.neoc_only} neoc-only workloads`
		)
		return 0
	elseif action == "run" then
		local args = pylib.parseArgs(rest, {
			{ name = "--neoc-image", required = true },
			{ name = "--resty-image", required = true },
			{ name = "--profile", required = true },
			{ name = "--cpus", default = "0,1" },
			{ name = "--rounds", kind = "int", default = 7 },
			{ name = "--network" },
			{ name = "--env", kind = "append" },
			{ name = "--case", kind = "append" },
			{ name = "--out", required = true },
		})
		if args.rounds < 3 then
			usage("use at least three rounds")
		end
		return record(args)
	elseif action == "check" then
		local args = pylib.parseArgs(rest, { { name = "current" }, { name = "baseline" }, { name = "--tolerance", kind = "float", default = 0.15 } })
		if not (args.tolerance >= 0 and args.tolerance < 1) then
			usage("tolerance must be in [0, 1)")
		end
		local current = pylib.readJson(args.current)
		local failures = paired.grade(current, pylib.readJson(args.baseline), args.tolerance)
		if not paired.bad_report(current) then
			local ratios = paired.ratio_check(current)
			ratio_gate.announce("modules", ratios)
			for _, line in ratio_gate.problems(ratios) do
				table.insert(failures, line)
			end
		end
		for _, line in failures do
			print(line)
		end
		return if #failures > 0 then 1 else 0
	end
	usage("the following arguments are required: action (inventory, table, run, check)")
	return 2
end

if pylib.isMain("paired.luau") then
	pylib.exit(main)
end

return paired

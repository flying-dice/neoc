--!nonstrict
-- Build immutable neoc snapshots, profile public Luau calls and compare paired samples.
--
--   scripts/lute.sh run crates/neoc/benchmarks/modules/run.luau list [--pending]
--   scripts/lute.sh run crates/neoc/benchmarks/modules/run.luau build DESTINATION
--   scripts/lute.sh run crates/neoc/benchmarks/modules/run.luau compare --baseline D --candidate D --out FILE --module M ...
--   scripts/lute.sh run crates/neoc/benchmarks/modules/run.luau profile SNAPSHOT MODULE OUT --iterations N ...
--
-- Lute v1.0.0's `process.run` has no timeout, so the 90 s limit Python put on each trial is gone.

local process = require("@lute/process")
local pylib = require("../lib/pylib")

local HERE = pylib.dirname(pylib.resolve((debug.info(1, "s"))))
local ROOT = pylib.parent(HERE, 4)
local PROFILE = "profiling"
local MAX_ITERATIONS = 1000000
local ROUNDS = 7
local TARGET_NS = 100000000

local run = {}
run.HERE = HERE
run.ROOT = ROOT
run.MAX_ITERATIONS = MAX_ITERATIONS
run.ROUNDS = ROUNDS
run.TARGET_NS = TARGET_NS

local function output(argv: { string }, cwd: string?): string
	return pylib.output(argv, { cwd = cwd or ROOT })
end

local function digest(path: string): string
	return pylib.sha256File(path)
end
run.digest = digest

local function write_json(path: string, data)
	if pylib.exists(path) then
		error(`[Errno 17] File exists: '{path}'`, 0)
	end
	pylib.write(path, pylib.dumps(data, { indent = 2 }) .. "\n")
end

local function put(t, key, value)
	local mt = getmetatable(t)
	if mt and mt.__order and t[key] == nil then
		table.insert(mt.__order, key)
	end
	t[key] = value
end

function run.build(destination: string)
	if not pylib.isDir(pylib.dirname(destination)) or pylib.exists(destination) then
		error("choose a new snapshot directory under an existing parent", 0)
	end
	if output({ "git", "status", "--porcelain" }) ~= "" then
		error("commit the code and fixtures locally before building a snapshot", 0)
	end
	local revision = output({ "git", "rev-parse", "HEAD" })
	local flags = {}
	local flag_order = {}
	for _, k in pylib.sortedKeys(process.env) do
		if k == "RUSTFLAGS" or k == "CARGO_ENCODED_RUSTFLAGS" or k == "CARGO_BUILD_TARGET" or pylib.startsWith(k, "CARGO_PROFILE_") then
			flags[k] = process.env[k]
			table.insert(flag_order, k)
		end
	end
	local settings = pylib.ordered({
		profile = PROFILE,
		rustc = output({ "rustc", "-vV" }),
		cargo = output({ "cargo", "-V" }),
		flags = pylib.ordered(flags, flag_order),
	}, { "profile", "rustc", "cargo", "flags" })
	-- Cargo reports the actual executable even with a custom target directory or target triple.
	local messages = output({ "cargo", "build", "--locked", "--profile", PROFILE, "-p", "neoc", "--bin", "neoc", "--message-format=json-render-diagnostics" })
	local binary
	for _, line in pylib.splitlines(messages) do
		local m = pylib.loads(line)
		if type(m) == "table" and not pylib.isNull(pylib.get(m, "executable")) and pylib.get(m, "executable") and m.target.name == "neoc" then
			binary = m.executable
			break
		end
	end
	if binary == nil then
		error("StopIteration", 0)
	end
	if output({ "git", "rev-parse", "HEAD" }) ~= revision or output({ "git", "status", "--porcelain" }) ~= "" then
		error("source changed while compiling", 0)
	end
	local staging = pylib.mkdtemp("w50-snapshot-", pylib.dirname(destination))
	local folder = staging .. "/snapshot"
	pylib.mkdirs(folder)
	pylib.run({ "cp", "-p", binary, folder .. "/neoc" })
	write_json(folder .. "/build.json", pylib.ordered({ commit = revision, sha256 = digest(folder .. "/neoc"), settings = settings }, { "commit", "sha256", "settings" }))
	pylib.run({ "mv", folder, destination })
	pylib.rmtree(staging)
end

function run.snapshot(folder: string)
	local meta = pylib.readJson(folder .. "/build.json")
	if meta.sha256 ~= digest(folder .. "/neoc") then
		error(`binary has changed: {folder}`, 0)
	end
	return meta
end

function run.write_driver(folder: string, module: string): string
	local name = string.match(module, "^@neoc/([a-z][a-z0-9_]*)$")
	if not name then
		error(`invalid module name: {module}`, 0)
	end
	-- a case keeps the file name it had before the rename to @neoc/*: std-fs.luau, lib-json.luau
	local found = pylib.glob(HERE .. "/cases", `*-{name}.luau`)[1]
	if found == nil then
		error(`no benchmark case for {module}`, 0)
	end
	local driver = folder .. "/" .. found
	local source = pylib.read(HERE .. "/cases/" .. found)
	local measure = pylib.read(HERE .. "/measure.luau")
	if pylib.startsWith(source, "-- benchmark-cleanup\n") then
		measure = "local cases, cleanup = make_cases()\nlocal function measure(make_cases)\n"
			.. measure
			.. "end\nlocal ok, failure = pcall(measure, function() return cases end)\nlocal cleaned, cleanup_failure = pcall(cleanup)\nif not ok then error(failure, 0) end\nif not cleaned then error(cleanup_failure, 0) end\n"
	end
	pylib.write(driver, "local function make_cases()\n" .. source .. "\nend\n" .. measure)
	return driver
end

function run.command(binary: string, driver: string, module: string, case, iterations, grants: { string })
	local allow = { module, "@neoc/time" }
	for _, g in grants do
		table.insert(allow, g)
	end
	local seen, joined = {}, {}
	for _, a in allow do
		if not seen[a] then
			seen[a] = true
			table.insert(joined, a)
		end
	end
	return { binary, "run", "--allow", table.concat(joined, ","), driver, tostring(case), tostring(iterations) }
end

--- What Python's `print(..., end="", file=sys.stderr)` does: the text as given, no added newline.
function run.write_stderr(text: string)
	pcall(process.run, { "sh", "-c", 'printf "%s" "$W50_TEXT" >&2' }, { stdio = "inherit", env = { W50_TEXT = text, PATH = process.env.PATH or "" } })
end

local function rust_panic(stderr: string): boolean
	for line in string.gmatch(stderr, "[^\r\n]+") do
		if string.match(line, "^thread '.+' panicked at ") or string.match(line, "^thread '.+' %(%d+%) panicked at ") then
			return true
		end
	end
	return false
end

function run.trial(binary: string, driver: string, module: string, case, iterations, grants)
	-- Profiling is a separate invocation. Even an inherited OTLP endpoint changes hot-path costs.
	local env = {}
	for k, v in process.env do
		if k ~= "NEOC_TRACE_ENDPOINT" and k ~= "NEOC_TRACE_BRIDGE" then
			env[k] = v
		end
	end
	local result = pylib.run(run.command(binary, driver, module, case, iterations, grants), { env = env, replaceEnv = true, cwd = pylib.dirname(driver) })
	if result.stderr ~= "" then
		run.write_stderr(result.stderr)
	end
	if result.code ~= 0 then
		error({ CalledProcessError = true, returncode = result.code, stdout = result.stdout, stderr = result.stderr }, 0)
	end
	if rust_panic(result.stderr) then
		error(`{module} case {case} emitted a Rust panic on standard error`, 0)
	end
	return pylib.strip(result.stdout)
end

function run.calibrate(sample: (number) -> any, limit: number, target_ns: number?)
	target_ns = target_ns or TARGET_NS
	local count = 1
	while true do
		local elapsed = math.max(1, math.floor(tonumber(sample(count)) :: number))
		if elapsed >= target_ns // 4 or count == limit then
			return math.max(1, math.min(limit, pylib.roundInt(count * target_ns / elapsed)))
		end
		count = math.min(limit, count * 8)
	end
end

local function trim(s: string): string
	return pylib.strip(s)
end

function run.host_info()
	local uname = pylib.run({ "uname", "-s" }).stdout
	local darwin = trim(uname) == "Darwin"
	local cpu = ""
	if darwin then
		cpu = output({ "sysctl", "-n", "machdep.cpu.brand_string" })
	elseif pylib.exists("/proc/cpuinfo") then
		for _, line in pylib.splitlines(pylib.read("/proc/cpuinfo")) do
			if pylib.startsWith(line, "model name") then
				cpu = trim(pylib.split(line, ":")[2] or "")
				break
			end
		end
	end
	local limits, limit_order = {}, {}
	for _, name in { "cpu.max", "memory.max" } do
		local path = "/sys/fs/cgroup/" .. name
		if pylib.isFile(path) then
			limits[name] = trim(pylib.read(path))
			table.insert(limit_order, name)
		end
	end
	local affinity = pylib.null
	if pylib.exists("/proc/self/status") then
		local list = string.match(pylib.read("/proc/self/status"), "Cpus_allowed_list:%s*([%d,%-]+)")
		if list then
			affinity = pylib.array()
			for part in string.gmatch(list, "[^,]+") do
				local a, b = string.match(part, "^(%d+)%-(%d+)$")
				if a then
					for i = tonumber(a), tonumber(b) do
						table.insert(affinity, i)
					end
				else
					table.insert(affinity, tonumber(part))
				end
			end
		end
	end
	local logical = tonumber(trim(pylib.run({ "getconf", "_NPROCESSORS_ONLN" }).stdout))
	return pylib.ordered({
		os = trim(uname) .. "-" .. trim(pylib.run({ "uname", "-r" }).stdout),
		machine = trim(pylib.run({ "uname", "-m" }).stdout),
		cpu = cpu,
		logical_cpus = logical or pylib.null,
		affinity = affinity,
		cgroup_limits = pylib.ordered(limits, limit_order),
	}, { "os", "machine", "cpu", "logical_cpus", "affinity", "cgroup_limits" })
end

function run.gain_pct(pair)
	return 100 * (pair.baseline - pair.candidate) / pair.baseline
end

function run.decision(cases, control: boolean)
	local names = pylib.keys(cases)
	if control then
		for _, name in names do
			if math.abs(cases[name].gain_pct) > 5 then
				return "noisy"
			end
		end
		return "stable"
	end
	local primary = cases[names[1]]
	local keep = primary.gain_pct >= 5 and primary.faster_pairs >= 6
	for i = 2, #names do
		if cases[names[i]].gain_pct < -5 then
			keep = false
		end
	end
	return if keep then "keep" else "review"
end

local SIDE_NAMES = { "baseline", "candidate" }

--- Whether a control report (read back from JSON) was taken with this baseline, host, grants and bounds. The grants
--- are compared as an array: a report written with no `--grant` holds `[]`, which reads back as an array, not as `{}`.
function run.control_usable(calibration, builds, host, args): boolean
	local calibration_max = pylib.get(calibration, "max_iterations") or MAX_ITERATIONS
	return calibration.control == true
		and pylib.equal(calibration.host, host)
		and calibration.builds.baseline.sha256 == builds.baseline.sha256
		and pylib.equal(calibration.grants, pylib.array(table.clone(args.grant)))
		and calibration.rounds == ROUNDS
		and calibration.target_sample_ms == args.sample_ms
		and calibration_max == args.max_iterations
end

function run.compare(args)
	if args.sample_ms < 1 then
		error("sample duration must be positive", 0)
	end
	if args.max_iterations < 1 then
		error("max iterations must be positive", 0)
	end
	if pylib.exists(args.out) then
		error("use a new report path", 0)
	end
	local builds = pylib.ordered({})
	for _, name in SIDE_NAMES do
		put(builds, name, run.snapshot(args[name]))
	end
	if not pylib.equal(builds.baseline.settings, builds.candidate.settings) then
		error("use matching compiler versions, profiles and build flags", 0)
	end
	local control = args.control == nil and builds.baseline.sha256 == builds.candidate.sha256
	local host = run.host_info()
	local calibration = nil
	if not control then
		if not args.control then
			error("first compare the baseline to itself, then supply that report with --control", 0)
		end
		calibration = pylib.readJson(args.control)
		if not run.control_usable(calibration, builds, host, args) then
			error("control report must use this baseline, host and grants", 0)
		end
	end
	local report = pylib.ordered({
		host = host,
		control_sha256 = if calibration then digest(args.control) else pylib.null,
		control = control,
		builds = builds,
		target_sample_ms = args.sample_ms,
		grants = pylib.array(table.clone(args.grant)),
		rounds = ROUNDS,
		max_iterations = args.max_iterations,
		modules = pylib.ordered({}),
	}, { "host", "control_sha256", "control", "builds", "target_sample_ms", "grants", "rounds", "max_iterations", "modules" })
	pylib.withTempDir(function(tmp)
		for _, module in args.module do
			local driver = run.write_driver(tmp, module)
			local function sample(side, case, count)
				return run.trial(args[side] .. "/neoc", driver, module, case, count, args.grant)
			end
			local names = pylib.splitlines(sample("baseline", 0, 1))
			local seen = {}
			local duplicate = false
			for _, n in names do
				if seen[n] then
					duplicate = true
				end
				seen[n] = true
			end
			if duplicate or not pylib.equal(pylib.array(names), pylib.array(pylib.splitlines(sample("candidate", 0, 1)))) then
				error("fixture must expose the same uniquely named cases in both binaries", 0)
			end
			if calibration then
				local previous = calibration.modules[module]
				if previous.decision ~= "stable" or previous.driver_sha256 ~= digest(driver) then
					error(`rerun baseline control for {module} with the current fixture on a quiet host`, 0)
				end
			end
			local cases = pylib.ordered({})
			for index, name in names do
				local count = run.calibrate(function(n)
					return sample("baseline", index, n)
				end, args.max_iterations, args.sample_ms * 1000000)
				local pairs_ = pylib.array()
				local gains = {}
				for n = 0, ROUNDS - 1 do
					local order = if n % 2 == 0 then { "baseline", "candidate" } else { "candidate", "baseline" }
					local pair = pylib.ordered({})
					for _, side in order do
						put(pair, side, math.floor(tonumber(sample(side, index, count))))
					end
					table.insert(pairs_, pair)
					table.insert(gains, run.gain_pct(pair))
				end
				local wins = 0
				for _, g in gains do
					if g > 0 then
						wins += 1
					end
				end
				put(cases, name, pylib.ordered({ iterations = count, pairs_ns = pairs_, gain_pct = pylib.float(pylib.median(gains)), faster_pairs = wins }, { "iterations", "pairs_ns", "gain_pct", "faster_pairs" }))
			end
			local scored = {}
			for _, name in pylib.keys(cases) do
				scored[name] = { gain_pct = cases[name].gain_pct.value, faster_pairs = cases[name].faster_pairs }
			end
			scored = pylib.ordered(scored, pylib.keys(cases))
			local result = run.decision(scored, control)
			put(report.modules, module, pylib.ordered({ driver_sha256 = digest(driver), decision = result, cases = cases }, { "driver_sha256", "decision", "cases" }))
			local shown = {}
			for _, name in pylib.keys(cases) do
				table.insert(shown, `'{name}': {pylib.floatRepr(pylib.round(cases[name].gain_pct.value, 2))}`)
			end
			print(module, result, "{" .. table.concat(shown, ", ") .. "}")
		end
	end)
	write_json(args.out, report)
	for _, name in pylib.keys(report.modules) do
		local d = report.modules[name].decision
		if d == "review" or d == "noisy" then
			return 1
		end
	end
	return 0
end

-- a module's name as scripts require it (`@neoc/json`), as it is registered with `#[mlua_ir::module("@neoc/json")]`
-- the names before the rename to @neoc/* (`std:fs`, `lib:json`), under which the dated results were recorded

--- Every module neoc's crates register, by the name scripts require it.
function run.registrations()
	local modules = {}
	for _, directory in { "neoc-vm-std", "neoc-vm-lib" } do
		local root = ROOT .. "/crates/" .. directory
		for _, file in pylib.walk(root) do
			if pylib.endsWith(file, ".rs") then
				for line in string.gmatch(pylib.read(root .. "/" .. file), "[^\n]+") do
					local name = string.match(line, '^%s*#%[mlua_ir::module%("(@neoc/[a-z0-9_]+)"%)')
					if name then
						modules[name] = true
					end
				end
			end
		end
	end
	return modules
end

--- A module's name today: a result recorded as `lib:json` measured `@neoc/json`.
function run.current_name(module: string): string
	local former = string.match(module, "^[a-z]+:([a-z0-9_]+)$")
	if former and (pylib.startsWith(module, "std:") or pylib.startsWith(module, "lib:")) then
		return "@neoc/" .. former
	end
	return module
end

function run.inventory(pending: boolean, out: ((string) -> ())?)
	out = out or print
	local measured = {}
	for _, dir in pylib.listdir(HERE .. "/results") do
		local report = HERE .. "/results/" .. dir .. "/comparison.json"
		if pylib.isDir(HERE .. "/results/" .. dir) and pylib.isFile(report) then
			for _, name in pylib.keys(pylib.readJson(report).modules) do
				measured[run.current_name(name)] = true
			end
		end
	end
	for _, module in pylib.sortedKeys(run.registrations()) do
		if not pending or not measured[module] then
			out(module .. "\t" .. (if measured[module] then "measured" else "unmeasured"))
		end
	end
end

local function main(argv: { string }): number
	local action = argv[1]
	local rest = { table.unpack(argv, 2) }
	if action == "list" then
		local args = pylib.parseArgs(rest, { { name = "--pending", kind = "flag" } })
		run.inventory(args.pending)
	elseif action == "build" then
		local args = pylib.parseArgs(rest, { { name = "destination" } })
		run.build(pylib.resolve(args.destination))
	elseif action == "compare" then
		local args = pylib.parseArgs(rest, {
			{ name = "--baseline", required = true },
			{ name = "--candidate", required = true },
			{ name = "--out", required = true },
			{ name = "--sample-ms", kind = "int", default = TARGET_NS // 1000000 },
			{ name = "--max-iterations", kind = "int", default = MAX_ITERATIONS },
			{ name = "--control" },
			{ name = "--module", kind = "append", required = true },
			{ name = "--grant", kind = "append" },
		})
		if #args.module == 0 then
			error({ usage = "the following arguments are required: --module" })
		end
		args.baseline, args.candidate = pylib.resolve(args.baseline), pylib.resolve(args.candidate)
		return run.compare(args)
	elseif action == "profile" then
		local args = pylib.parseArgs(rest, {
			{ name = "snapshot" },
			{ name = "module" },
			{ name = "out" },
			{ name = "--case", kind = "int", default = 1 },
			{ name = "--iterations", kind = "int", required = true },
			{ name = "--grant", kind = "append" },
		})
		run.snapshot(args.snapshot)
		if args.case < 1 or args.iterations < 1 then
			error("case and iterations must be positive", 0)
		end
		pylib.withTempDir(function(tmp)
			local driver = run.write_driver(tmp, args.module)
			local launcher = ROOT .. "/crates/neocloud/benchmarks/diagnostics/cpu.sh"
			local argv2 = { launcher, pylib.resolve(args.out) }
			for _, a in run.command(pylib.resolve(args.snapshot) .. "/neoc", driver, args.module, args.case, args.iterations, args.grant) do
				table.insert(argv2, a)
			end
			local result = process.run(argv2, { cwd = tmp, stdio = "inherit" })
			if result.exitcode ~= 0 then
				error(`Command '{table.concat(argv2, " ")}' returned non-zero exit status {result.exitcode}.`, 0)
			end
		end)
	else
		error({ usage = "the following arguments are required: action (list, build, compare, profile)" })
	end
	return 0
end

if pylib.isMain("run.luau") then
	pylib.exit(main)
end

return run

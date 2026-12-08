--!nonstrict
-- Matched cold Lua CLI probes with per-trial correctness checks.
--
--   scripts/lute.sh run crates/neocloud/benchmarks/features/cli_cases.luau --neoc-bin PATH --runner R --revision SHA \
--       --image-id ID --out DIR [--resty-bin PATH] [--baseline FILE] [--rounds N] [--tolerance X] [--noise-floor-ms X]
--
-- Lute v1.0.0's `process.run` has no timeout (the Python `timeout=30` ended a trial as `{"outcome": "timeout"}`; a
-- hung trial is not cut short here) and no stdin handle: the child's stdin is a pipe nothing writes to rather than
-- /dev/null.

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local cli_cases = {}

cli_cases.CASES = pylib.array({ "cli-inline", "cli-args", "cli-require", "cli-error" })
local CASES = cli_cases.CASES
local SIDES = { "neoc", "openresty" }
cli_cases.SIDES = SIDES

local function sorted_keys_equal(a, b): boolean
	local ka, kb = pylib.sortedKeys(a), pylib.sortedKeys(b)
	return pylib.equal(pylib.array(ka), pylib.array(kb))
end

--- The (neoc argv, openresty argv, expected stdout) of a case, writing its fixture files under `work`.
function cli_cases.plan(case, work)
	if case == "cli-inline" then
		return pylib.array({ "run", "-e", "print(1 + 2)" }), pylib.array({ "-e", "print(1 + 2)" }), "3\n"
	end
	if case == "cli-args" then
		pylib.write(work .. "/args.lua", 'local values = _NEOC_ARGS or arg\nprint(values[1] .. ":" .. values[2])\n')
		return pylib.array({ "run", "args.lua", "alpha", "beta" }), pylib.array({ "args.lua", "alpha", "beta" }), "alpha:beta\n"
	end
	if case == "cli-require" then
		pylib.mkdirs(work .. "/fixture/values")
		pylib.write(work .. "/fixture/values/one.lua", 'return { value = "ready" }\n')
		pylib.write(
			work .. "/require.lua",
			'package.path = "./fixture/?.lua"\n'
				.. 'local a = require("values.one")\n'
				.. 'local b = require("values.one")\n'
				.. 'assert(a == b and package.loaded["values.one"] == a)\n'
				.. "print(a.value)\n"
		)
		return pylib.array({ "run", "require.lua" }), pylib.array({ "require.lua" }), "ready\n"
	end
	if case == "cli-error" then
		pylib.write(work .. "/failure.lua", 'local line = 2\nerror("parity-sentinel")\n')
		return pylib.array({ "run", "failure.lua" }), pylib.array({ "failure.lua" }), ""
	end
	error(`Unknown CLI case {case}`, 0)
end

local has_timeout: boolean? = nil

local function with_timeout(command)
	if has_timeout == nil then
		has_timeout = pylib.run({ "sh", "-c", "command -v timeout >/dev/null 2>&1" }).code == 0
	end
	if not has_timeout then
		return command
	end
	local wrapped = { "timeout", "30" }
	for _, part in command do
		table.insert(wrapped, part)
	end
	return wrapped
end

function cli_cases.trial(runtime, command, work, env, expected, expected_exit, diagnostic)
	expected_exit = expected_exit or 0
	diagnostic = diagnostic or ""
	-- The clock covers only the child's launch and run: `direct` hands the argv to Lute's `process.run` with no
	-- wrapper shell, no `timeout` and no capture folder (those would be inside the interval); a trial's output is a few
	-- lines, so the direct path cannot truncate it.
	local result = pylib.run(command, { cwd = work, env = env, replaceEnv = true, direct = true })
	local elapsed = result.wall_ns
	return pylib.ordered({
		runtime = runtime,
		command = command,
		duration_ns = elapsed,
		exit = result.code,
		stdout = result.stdout,
		stderr = result.stderr,
		valid = result.code == expected_exit and result.stdout == expected and string.find(result.stderr, diagnostic, 1, true) ~= nil,
	}, { "runtime", "command", "duration_ns", "exit", "stdout", "stderr", "valid" })
end

function cli_cases.resolve_executable(binary)
	local found = pylib.run({ "sh", "-c", 'command -v "$1"', "sh", binary })
	local path = pylib.strip(found.stdout)
	if found.code ~= 0 or path == "" then
		error(`Executable not found: {binary}`, 0)
	end
	local real = pylib.run({ "realpath", path })
	if real.code == 0 and pylib.strip(real.stdout) ~= "" then
		return pylib.strip(real.stdout)
	end
	return pylib.resolve(path)
end

local function merged(command)
	local argv = { "sh", "-c", '"$@" 2>&1', "sh" }
	for _, part in command do
		table.insert(argv, part)
	end
	local result = pylib.run(with_timeout(argv))
	if result.code ~= 0 then
		error(`Command '{table.concat(command, " ")}' returned non-zero exit status {result.code}.`, 0)
	end
	return result.stdout
end

function cli_cases.runtime_versions(neoc, resty)
	return pylib.ordered({
		neoc = merged({ neoc, "--version" }),
		openresty = merged({ resty, "-V" }),
	}, { "neoc", "openresty" })
end

--- A case's argv for both sides, expected output, expected exit, required stderr and fixture identity (the SHA-256 of
--- its checks), writing its fixture files under `work`.
function cli_cases.fixture(case, work)
	local neo_args, resty_args, expected = cli_cases.plan(case, work)
	local inputs = {}
	for _, relative in pylib.walk(work) do
		if pylib.endsWith(relative, ".lua") then
			inputs[relative] = pylib.read(work .. "/" .. relative)
		end
	end
	local expected_exit = if case == "cli-error" then 1 else 0
	local diagnostic = { neoc = "", openresty = "" }
	if case == "cli-error" then
		diagnostic = { neoc = "failure.lua:2: parity-sentinel", openresty = "failure.lua:2: parity-sentinel" }
	end
	local checks = pylib.array({ inputs, neo_args, resty_args, expected, expected_exit, diagnostic })
	local fixture = pylib.sha256(pylib.dumps(checks, { sortKeys = true }))
	return neo_args, resty_args, expected, expected_exit, diagnostic, fixture
end

function cli_cases.record(case, out, rounds, neoc, resty)
	pylib.mkdirs(out)
	local records = {}
	local directory = pylib.mkdtemp("neoc-feature-cli-")
	local summary
	local ok, failure = pcall(function()
		local work = directory
		local home = work .. "/home"
		pylib.mkdirs(home)
		local env = {}
		for _, key in { "PATH", "TMPDIR", "SystemRoot" } do
			if pylib.env(key) ~= nil then
				env[key] = pylib.env(key)
			end
		end
		env.HOME = home
		env.XDG_CONFIG_HOME = home
		env.XDG_DATA_HOME = home
		env.XDG_CACHE_HOME = home
		env.LANG = "C"
		env.LC_ALL = "C"
		local neo_args, resty_args, expected, expected_exit, diagnostic, fixture = cli_cases.fixture(case, work)
		local neo_command = pylib.array({ neoc })
		for _, a in neo_args do
			table.insert(neo_command, a)
		end
		local resty_command = pylib.array({ resty })
		for _, a in resty_args do
			table.insert(resty_command, a)
		end
		local command = { neoc = neo_command, openresty = resty_command }
		local lines = {}
		for number = 0, rounds do
			local order = if number % 2 == 1 then { "neoc", "openresty" } else { "openresty", "neoc" }
			for _, runtime in order do
				local row = cli_cases.trial(runtime, command[runtime], work, env, expected, expected_exit, diagnostic[runtime])
				local record = pylib.ordered({
					round = number,
					preflight = number == 0,
				}, { "round", "preflight" })
				for _, key in pylib.keys(row) do
					record[key] = row[key]
				end
				local order_keys = { "round", "preflight" }
				for _, key in pylib.keys(row) do
					table.insert(order_keys, key)
				end
				pylib.ordered(record, order_keys)
				table.insert(lines, pylib.dumps(record))
				pylib.write(out .. "/trials.jsonl", table.concat(lines, "\n") .. "\n")
				table.insert(records, record)
			end
			if number == 0 then
				local all_valid = true
				for _, record in records do
					all_valid = all_valid and record.valid == true
				end
				if not all_valid then
					break
				end
			end
		end
		local valid = #records == 2 * (rounds + 1)
		for _, record in records do
			valid = valid and record.valid == true
		end
		summary = pylib.ordered({
			fixture = fixture,
			valid = valid,
			expected_stdout = expected,
			expected_exit = expected_exit,
			required_stderr = pylib.ordered(diagnostic, { "neoc", "openresty" }),
		}, { "fixture", "valid", "expected_stdout", "expected_exit", "required_stderr" })
		if valid then
			local pairs_ns = pylib.array({})
			for number = 1, rounds do
				local pair = pylib.ordered({}, {})
				local pair_order = {}
				for _, row in records do
					if row.round == number then
						pair[row.runtime] = row.duration_ns
						table.insert(pair_order, row.runtime)
					end
				end
				table.insert(pairs_ns, pylib.ordered(pair, pair_order))
			end
			summary.pairs_ns = pairs_ns
			local medians = {}
			for _, runtime in SIDES do
				local values = {}
				for _, pair in pairs_ns do
					table.insert(values, pair[runtime])
				end
				medians[runtime] = pylib.median(values)
			end
			summary.median_ns = pylib.ordered(medians, { "neoc", "openresty" })
			local ratios = {}
			for _, pair in pairs_ns do
				table.insert(ratios, pair.neoc / pair.openresty)
			end
			summary.median_ratio = pylib.median(ratios)
			pylib.ordered(summary, {
				"fixture",
				"valid",
				"expected_stdout",
				"expected_exit",
				"required_stderr",
				"pairs_ns",
				"median_ns",
				"median_ratio",
			})
		end
	end)
	pylib.rmtree(directory)
	if not ok then
		error(failure, 0)
	end
	return summary
end

--- `args` holds pytest_args, neoc_bin, resty_bin, case, rounds.
function cli_cases.compare_cli(args, out)
	if #args.pytest_args > 0 then
		error("CLI comparisons take --neoc-bin and --resty-bin", 0)
	end
	local neoc = cli_cases.resolve_executable(args.neoc_bin)
	local resty = cli_cases.resolve_executable(args.resty_bin)
	local summary = cli_cases.record(args.case, out, args.rounds, neoc, resty)
	summary.versions = cli_cases.runtime_versions(neoc, resty)
	local keys = pylib.keys(summary)
	pylib.ordered(summary, keys)
	pylib.write(out .. "/summary.json", pylib.dumps(summary, { indent = 2 }) .. "\n")
	local valid = summary.valid
	print(`{args.case}: {if valid then "validated paired trials" else "response validation failed"} ({out})`)
	return if valid then 0 else 1
end

--- The environment of a report as the comparison reads it. The Luau tool writes no `python` field (the Python
--- interpreter's version is not part of a Luau run), so that field is ignored when it is present in a pre-port
--- reference, as `grade_libraries.source_for_replay` ignores `cpu_model`.
function cli_cases.comparable_environment(environment)
	local copy = pylib.deepcopy(environment)
	copy.python = nil
	local mt = getmetatable(copy)
	if mt and mt.__order then
		local kept = {}
		for _, k in mt.__order do
			if k ~= "python" then
				table.insert(kept, k)
			end
		end
		mt.__order = kept
	end
	return copy
end

function cli_cases.grade(before, after, tolerance, floor_ns)
	for _, key in { "schema", "environment", "rounds" } do
		local old, new = before[key], after[key]
		if key == "environment" then
			old, new = cli_cases.comparable_environment(old), cli_cases.comparable_environment(new)
		end
		if not pylib.equal(old, new) then
			return pylib.array({ `CLI reference requires matching {key}` })
		end
	end
	if not sorted_keys_equal(before.cases, after.cases) then
		return pylib.array({ "CLI reference requires the same case selection" })
	end
	local problems = pylib.array({})
	for _, case in pylib.keys(after.cases) do
		local row = after.cases[case]
		local old = before.cases[case]
		if not row.valid or not old.valid then
			table.insert(problems, `{case}: failed response validation`)
			continue
		end
		if row.fixture ~= old.fixture then
			table.insert(problems, `{case}: workload changed`)
			continue
		end
		if #row.pairs_ns ~= after.rounds or #old.pairs_ns ~= after.rounds then
			table.insert(problems, `{case}: missing paired trials`)
			continue
		end
		for _, runtime in SIDES do
			local previous = old.median_ns[runtime]
			local current = row.median_ns[runtime]
			local change = if runtime == "openresty" then math.abs(current - previous) else current - previous
			if change > previous * tolerance + floor_ns then
				table.insert(
					problems,
					`{case}: {runtime} median changed from {pylib.fixed(previous / 1e6, 3)} ms to {pylib.fixed(current / 1e6, 3)} ms`
				)
			end
		end
	end
	return problems
end

local function cpuset(): { number }
	local status = pylib.isFile("/proc/self/status") and pylib.read("/proc/self/status") or ""
	local list = string.match(status, "Cpus_allowed_list:%s*([^\n]+)")
	local cpus = {}
	if list then
		for part in string.gmatch(list, "[^,]+") do
			local a, b = string.match(part, "^%s*(%d+)%-(%d+)")
			if a then
				for i = tonumber(a), tonumber(b) do
					table.insert(cpus, i)
				end
			else
				table.insert(cpus, tonumber(pylib.strip(part)))
			end
		end
	end
	return cpus
end

local function cpu_model(): string
	local cpu = if pylib.isFile("/proc/cpuinfo") then pylib.read("/proc/cpuinfo") else ""
	for _, line in pylib.splitlines(cpu) do
		if pylib.startsWith(line, "model name") or pylib.startsWith(line, "Processor") or pylib.startsWith(line, "CPU part") then
			return pylib.strip(pylib.split(line, ":")[2] or "")
		end
	end
	return pylib.strip(pylib.run({ "uname", "-m" }).stdout)
end

function cli_cases.compare_suite(args)
	local out = pylib.resolve(args.out)
	pylib.mkdirs(out)
	if #pylib.listdir(out) > 0 then
		error(`Use an empty results directory: {out}`, 0)
	end
	local neoc = cli_cases.resolve_executable(args.neoc_bin)
	local resty = cli_cases.resolve_executable(args.resty_bin)
	local versions = cli_cases.runtime_versions(neoc, resty)
	local release = pylib.read("/etc/os-release")
	local environment = pylib.ordered({
		runner = args.runner,
		openresty = versions.openresty,
		os = release,
		cpu_model = cpu_model(),
		cpuset = pylib.array(cpuset()),
		arch = pylib.strip(pylib.run({ "uname", "-m" }).stdout),
	}, { "runner", "openresty", "os", "cpu_model", "cpuset", "arch" })
	local report = pylib.ordered({
		schema = 1,
		environment = environment,
		versions = versions,
		rounds = args.rounds,
		source = args.revision,
		openresty_image_id = args.image_id,
		neoc_binary_sha256 = pylib.sha256File(neoc),
		cases = pylib.ordered({}, {}),
	}, { "schema", "environment", "versions", "rounds", "source", "openresty_image_id", "neoc_binary_sha256", "cases" })
	local problems = pylib.array({})
	local case_order = {}
	for _, case in CASES do
		local row = cli_cases.record(case, out .. "/" .. case, args.rounds, neoc, resty)
		report.cases[case] = row
		table.insert(case_order, case)
		pylib.ordered(report.cases, case_order)
		if row.valid then
			local parts = {}
			for _, key in pylib.keys(row.median_ns) do
				table.insert(parts, `{key} {pylib.fixed(row.median_ns[key] / 1e6, 3)} ms`)
			end
			print(`{case}: {table.concat(parts, ", ")}`)
		else
			table.insert(problems, `{case}: failed response validation`)
		end
	end
	pylib.write(out .. "/baseline.json", pylib.dumps(report, { indent = 2 }) .. "\n")
	if args.baseline then
		for _, problem in cli_cases.grade(pylib.readJson(args.baseline), report, args.tolerance, args.noise_floor_ms * 1e6) do
			table.insert(problems, problem)
		end
	end
	pylib.write(
		out .. "/gate.json",
		pylib.dumps(pylib.ordered({ passed = #problems == 0, problems = problems }, { "passed", "problems" }), { indent = 2 }) .. "\n"
	)
	for _, problem in problems do
		print(problem)
	end
	return if #problems > 0 then 1 else 0
end

local function main(argv)
	local ok, args = pcall(pylib.parseArgs, argv, {
		{ name = "--neoc-bin", required = true },
		{ name = "--resty-bin", default = "/usr/local/openresty/bin/resty" },
		{ name = "--runner", required = true },
		{ name = "--revision", required = true },
		{ name = "--image-id", required = true },
		{ name = "--out", required = true },
		{ name = "--baseline" },
		{ name = "--rounds", kind = "int", default = 10 },
		{ name = "--tolerance", kind = "float", default = 0.15 },
		{ name = "--noise-floor-ms", kind = "float", default = 1 },
	})
	if not ok then
		error(args, 0)
	end
	if args.rounds < 3 or not (args.tolerance >= 0 and args.tolerance < 1) or not (args.noise_floor_ms >= 0 and args.noise_floor_ms < math.huge) then
		error({ usage = "Use at least three rounds and finite non-negative tolerances" }, 0)
	end
	return cli_cases.compare_suite(args)
end

if pylib.isMain("cli_cases.luau") then
	pylib.exit(main)
end

return cli_cases

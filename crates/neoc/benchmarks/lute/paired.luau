--!nonstrict
-- Paired neoc-vs-Lute trials (decision 026): the same Luau script on both runtimes, in the same container.
--
--     scripts/lute.sh run crates/neoc/benchmarks/lute/paired.luau run --neoc PATH --lute PATH --out FILE [--pairs N] [--case ID ...]
--     scripts/lute.sh run crates/neoc/benchmarks/lute/paired.luau table FILE
--
-- `run` writes the fixtures to a scratch directory, checks that every workload prints the same output on both
-- runtimes (a difference is a correctness failure and that workload is not timed), then runs `--pairs` rounds. Each
-- round runs every workload once on each runtime, alternating which runtime goes first and rotating the workload order,
-- and records the cost per operation. The ratio is neoc / Lute per round; the reported ratio is the median of those
-- paired ratios, graded by the module kit's gate (ratio_gate: pass up to 1.1, warn above, fail above 1.5).
--
-- Lute v1.0.0's `process.run` has no timeout, so the 300 s limit Python put on each process is gone.

local pylib = require("../lib/pylib")
local fixtures = require("./fixtures")
local ratio_gate = require("../openresty/ratio_gate")

local HERE = pylib.dirname(pylib.resolve((debug.info(1, "s"))))
local MAX_RATIO, WARN_RATIO = ratio_gate.MAX_RATIO, ratio_gate.WARN_RATIO
local RUNTIMES = { "neoc", "lute" }

local paired = {}
paired.HERE = HERE
paired.RUNTIMES = RUNTIMES

--- A workload that cannot be graded: an error exit, unparsable output, or output differing between runtimes.
local function workload_error(message: string)
	return { WorkloadError = true, message = message }
end
paired.workload_error = workload_error

local function message_of(err): string
	if type(err) == "table" and err.WorkloadError then
		return err.message
	end
	return tostring(err)
end

local function put(t, key, value)
	local mt = getmetatable(t)
	if mt and mt.__order and t[key] == nil then
		table.insert(mt.__order, key)
	end
	t[key] = value
end

function paired.load_manifest(path: string?)
	return pylib.readJson(path or HERE .. "/workloads.json")
end

--- The argv that runs `script` with `args` (`key=value` strings) on one runtime.
function paired.command(runtime: string, binary: string, script: string, args: { string })
	local argv
	if runtime == "neoc" then
		argv = { binary, "run", "--no-prompt", script } -- every argument after the script is its own
	else
		argv = { binary, "run", script }
	end
	for _, a in args do
		table.insert(argv, a)
	end
	return argv
end

function paired.script_args(workload, mode: string): { string }
	if workload.kind == "process" then
		return {} -- startup: the script takes nothing and prints nothing
	end
	local args = { `mode={mode}` }
	if mode == "time" and workload.kind == "warm" then
		table.insert(args, `iters={pylib.numberRepr(workload.iters)}`)
		table.insert(args, `warm={pylib.numberRepr(workload.warm)}`)
	else
		table.insert(args, "iters=1")
		table.insert(args, "warm=0")
	end
	local extra = pylib.get(workload, "args") or {}
	for _, key in pylib.sortedKeys(extra) do
		table.insert(args, `{key}={extra[key]}`)
	end
	return args
end

--- Run one process; returns (returncode, stdout, stderr, wall nanoseconds).
--- `full` captures through files (nothing can be cut short, but the process is launched under a shell, so the wall
--- time is not the child's alone): for output that can be large, as a check's. Timed samples leave it off and read
--- only the driver's short ELAPSED_NS line, or no output at all.
function paired.execute(argv: { string }, cwd: string?, env: { [string]: string }?, full: boolean?)
	local result = pylib.run(argv, { cwd = cwd, env = env, direct = not full })
	return result.code, result.stdout, result.stderr, result.wall_ns
end

--- (elapsed ns, iterations) from the driver's `ELAPSED_NS <n> ITERS <k>` line.
function paired.parse_elapsed(stdout: string)
	for line in string.gmatch(stdout, "[^\r\n]+") do
		local a, b, c, d = string.match(line, "^%s*(%S+)%s+(%S+)%s+(%S+)%s+(%S+)%s*$")
		if a == "ELAPSED_NS" and c == "ITERS" and tonumber(b) and tonumber(d) then
			return tonumber(b), tonumber(d)
		end
	end
	error(workload_error(`no ELAPSED_NS line in {string.format("%q", string.sub(stdout, 1, 200))}`), 0)
end

--- A JSON number as its spelling, tagged so that it never equals the string of the same digits (`42` is not `"42"`).
local function number_literal(text: string)
	return { __number = text }
end

--- Byte-identical output, or for `compare: json` the same JSON value: the same members with the same number
--- literals, in any member order. Lute's `@std/json` writes an object's members in `pairs` order, which differs
--- between two runs of Lute itself, so the text alone cannot be the check.
function paired.same_output(neoc: string, lute: string, compare: string): boolean
	if compare ~= "json" then
		return neoc == lute
	end
	local ok_a, a = pcall(pylib.loads, neoc, nil, number_literal)
	local ok_b, b = pcall(pylib.loads, lute, nil, number_literal)
	if not ok_a or not ok_b then
		return false
	end
	return pylib.equal(a, b)
end

--- Run the workload's check mode on both runtimes; equal output and a clean exit, or WorkloadError.
function paired.check(workload, binaries, cwd, env)
	local outputs = {}
	for _, runtime in RUNTIMES do
		local argv = paired.command(runtime, binaries[runtime], workload.script, paired.script_args(workload, "check"))
		local code, out, err = paired.execute(argv, cwd, env, true)
		if code ~= 0 then
			error(workload_error(`{runtime} exited {code}: {string.sub(err, -500)}`), 0)
		end
		outputs[runtime] = out
	end
	local compare = pylib.get(workload, "compare") or "bytes"
	if not paired.same_output(outputs.neoc, outputs.lute, compare) then
		error(
			workload_error(
				`output differs: neoc sha256 {pylib.sha256(outputs.neoc)} ({#outputs.neoc} bytes), lute sha256 {pylib.sha256(outputs.lute)} ({#outputs.lute} bytes)`
			),
			0
		)
	end
	return pylib.ordered({
		sha256 = pylib.sha256(outputs.lute),
		bytes = #outputs.lute,
		compare = compare,
		byte_identical = outputs.neoc == outputs.lute,
	}, { "sha256", "bytes", "compare", "byte_identical" })
end

--- Nanoseconds per operation for one trial of one runtime.
function paired.sample(workload, runtime: string, binary: string, cwd: string?, env)
	local argv = paired.command(runtime, binary, workload.script, paired.script_args(workload, "time"))
	local kind = workload.kind
	local launches = if kind == "warm" then 1 else workload.launches
	local total = 0
	for _ = 1, launches do
		local code, out, err, wall = paired.execute(argv, cwd, env)
		if code ~= 0 then
			error(workload_error(`{runtime} exited {code}: {string.sub(err, -500)}`), 0)
		end
		if kind == "process" then
			total += wall
		else
			local elapsed, iters = paired.parse_elapsed(out)
			total += elapsed / iters
		end
	end
	return total / launches
end

--- Medians and the median paired ratio from {neoc = {...}, lute = {...}} (equal length, same rounds).
function paired.summarise(samples)
	local ratios = {}
	for i, n in samples.neoc do
		local l = samples.lute[i]
		if l == nil then
			break
		end
		if l > 0 then
			table.insert(ratios, n / l)
		end
	end
	local ratio = if #ratios > 0 then pylib.median(ratios) else nil
	local boxed = pylib.array()
	for _, r in ratios do
		table.insert(boxed, pylib.float(r))
	end
	return pylib.ordered({
		neoc_median_ns = pylib.median(samples.neoc),
		lute_median_ns = pylib.median(samples.lute),
		pair_ratios = boxed,
		ratio = if ratio then ratio else pylib.null,
		verdict = ratio_gate.verdict(ratio),
		within_15_percent = ratio ~= nil and ratio >= 0.85 and ratio <= 1.15,
	}, { "neoc_median_ns", "lute_median_ns", "pair_ratios", "ratio", "verdict", "within_15_percent" })
end

--- Which runtime goes first in a round: alternating, so neither always runs on a warmer machine.
function paired.order_for(round_index: number): { string }
	return if round_index % 2 == 0 then { "neoc", "lute" } else { "lute", "neoc" }
end

function paired.rotated(items, round_index: number)
	local count = #items
	local shift = if count > 0 then round_index % count else 0
	local out = {}
	for i = shift + 1, count do
		table.insert(out, items[i])
	end
	for i = 1, shift do
		table.insert(out, items[i])
	end
	return out
end

function paired.provenance()
	local cpu = ""
	if pylib.exists("/proc/cpuinfo") then
		for _, line in pylib.splitlines(pylib.read("/proc/cpuinfo")) do
			local lowered = string.lower(line)
			if pylib.startsWith(lowered, "model name") or pylib.startsWith(lowered, "cpu part") or pylib.startsWith(lowered, "hardware") then
				cpu = pylib.strip(string.sub(line, string.find(line, ":", 1, true) + 1))
				break
			end
		end
	end
	local cpus = tonumber(pylib.strip(pylib.run({ "getconf", "_NPROCESSORS_ONLN" }).stdout))
	local function env(name)
		return pylib.env(name) or ""
	end
	return pylib.ordered({
		evidence = "local",
		note = "local Docker evidence, not a GitHub reference",
		profile = pylib.env("NEOC_LUTE_BENCH_PROFILE") or "local-docker",
		variant = env("NEOC_LUTE_BENCH_VARIANT"),
		neoc_rev = env("NEOC_GIT_REV"),
		lute_image = env("NEOC_LUTE_BENCH_LUTE_IMAGE"),
		build_image = env("NEOC_LUTE_BENCH_RUST_IMAGE"),
		machine = pylib.strip(pylib.run({ "uname", "-m" }).stdout),
		kernel = pylib.strip(pylib.run({ "uname", "-r" }).stdout),
		cpu = cpu,
		cpus_available = cpus or pylib.null,
		started = pylib.utcNow(),
	}, { "evidence", "note", "profile", "variant", "neoc_rev", "lute_image", "build_image", "machine", "kernel", "cpu", "cpus_available", "started" })
end

--- The workloads `cases` names (every one when none is named), in the manifest's order. A name the manifest does
--- not hold ends the run before anything is measured.
function paired.select(manifest, cases)
	local ids, known = {}, {}
	for _, w in manifest.workloads do
		table.insert(ids, w.id)
		known[w.id] = true
	end
	local unknown = {}
	local wanted = {}
	for _, c in cases or {} do
		wanted[c] = true
		if not known[c] and not table.find(unknown, c) then
			table.insert(unknown, c)
		end
	end
	if #unknown > 0 then
		table.sort(unknown)
		error({ systemExit = `unknown --case {table.concat(unknown, ", ")}; the workloads are: {table.concat(ids, ", ")}` }, 0)
	end
	local selected = {}
	local any = cases ~= nil and #cases > 0
	for _, w in manifest.workloads do
		if not any or wanted[w.id] then
			table.insert(selected, w)
		end
	end
	return selected
end

function paired.human(ns: number): string
	if ns >= 1e6 then
		return `{pylib.fixed(ns / 1e6, 2)} ms`
	elseif ns >= 1e3 then
		return `{pylib.fixed(ns / 1e3, 1)} µs`
	end
	return `{pylib.fixed(ns, 0)} ns`
end

local function num(x)
	return if pylib.isFloat(x) then x.value else x
end

function paired.table(report): string
	local lines = {
		"| Workload | neoc median | Lute median | Ratio (neoc/Lute) | Samples | Verdict |",
		"| --- | ---: | ---: | ---: | ---: | --- |",
	}
	for _, name in pylib.keys(report.workloads) do
		local entry = report.workloads[name]
		if not pylib.isNull(pylib.get(entry, "ratio")) and entry.ratio ~= nil then
			table.insert(
				lines,
				`| {name} | {paired.human(num(entry.neoc_median_ns))} | {paired.human(num(entry.lute_median_ns))} | `
					.. `{pylib.fixed(num(entry.ratio), 2)} | {#entry.pair_ratios} | {entry.verdict} |`
			)
		else
			local why = pylib.get(entry, "error") or pylib.get(entry, "reason") or ""
			table.insert(lines, `| {name} | | | | | {pylib.get(entry, "verdict") or ""}: {why} |`)
		end
	end
	return table.concat(lines, "\n")
end

function paired.run(args)
	local manifest = paired.load_manifest()
	local workloads = paired.select(manifest, args.case)
	local binaries = { neoc = args.neoc, lute = args.lute }
	local env = { NEOC_ALLOW = manifest.allow }
	local versions = pylib.ordered({}, RUNTIMES)
	for _, runtime in RUNTIMES do
		local ok, result = pcall(pylib.run, { binaries[runtime], "--version" })
		versions[runtime] = if ok then pylib.strip(result.stdout) else ""
	end

	local work = pylib.mkdtemp("neoc-lute-", args.scratch)
	local results = pylib.ordered({})
	local report
	local ok, err = pcall(function()
		for _, name in pylib.listdir(HERE .. "/workloads") do
			pylib.copy(HERE .. "/workloads/" .. name, work .. "/" .. name)
		end
		local digests = fixtures.write(work)
		local timed = {}
		for _, workload in workloads do
			local entry = pylib.ordered({})
			for _, key in { "kind", "story" } do
				if workload[key] ~= nil then
					put(entry, key, workload[key])
				end
			end
			for _, key in { "iters", "warm", "launches", "args", "reason" } do
				if workload[key] ~= nil then
					put(entry, key, workload[key])
				end
			end
			put(results, workload.id, entry)
			if workload.kind == "placeholder" then
				put(entry, "verdict", "not measured")
			else
				local ok_check, output = pcall(paired.check, workload, binaries, work, env)
				if ok_check then
					put(entry, "output", output)
					put(entry, "samples_ns", pylib.ordered({ neoc = pylib.array(), lute = pylib.array() }, RUNTIMES))
					put(entry, "order", pylib.array())
					table.insert(timed, workload)
				else
					put(entry, "verdict", "fail")
					put(entry, "error", `correctness: {message_of(output)}`)
					pylib.eprint(`correctness failure: {workload.id}: {message_of(output)}`)
				end
			end
		end

		for round_index = 0, args.pairs - 1 do
			local order = paired.order_for(round_index)
			for _, workload in paired.rotated(timed, round_index) do
				local entry = results[workload.id]
				if entry.error == nil then
					local pair = {}
					local ok_run, failure = pcall(function()
						for _, runtime in order do
							pair[runtime] = paired.sample(workload, runtime, binaries[runtime], work, env)
						end
					end)
					if not ok_run then
						put(entry, "verdict", "fail")
						put(entry, "error", `run: {message_of(failure)}`)
					else
						for _, runtime in RUNTIMES do
							table.insert(entry.samples_ns[runtime], pylib.float(pair[runtime]))
						end
						table.insert(entry.order, pylib.array(table.clone(order)))
					end
				end
			end
			pylib.eprint(`round {round_index + 1}/{args.pairs} done`)
		end

		for _, workload in timed do
			local entry = results[workload.id]
			if entry.error == nil then
				local raw = { neoc = {}, lute = {} }
				for _, runtime in RUNTIMES do
					for _, v in entry.samples_ns[runtime] do
						table.insert(raw[runtime], num(v))
					end
				end
				local summary = paired.summarise(raw)
				for _, key in pylib.keys(summary) do
					local value = summary[key]
					if key == "neoc_median_ns" or key == "lute_median_ns" or key == "ratio" then
						if type(value) == "number" then
							value = pylib.float(value)
						end
					end
					put(entry, key, value)
				end
			end
		end
		report = pylib.ordered({
			provenance = paired.provenance(),
			versions = versions,
			pairs = args.pairs,
			gate = pylib.ordered({ warn_above = pylib.float(WARN_RATIO), fail_above = pylib.float(MAX_RATIO) }, { "warn_above", "fail_above" }),
			fixtures = digests,
			workloads = results,
		}, { "provenance", "versions", "pairs", "gate", "fixtures", "workloads" })
	end)
	pylib.rmtree(work)
	if not ok then
		error(err, 0)
	end
	pylib.write(args.out, pylib.dumps(report, { indent = 2 }) .. "\n")
	print(paired.table(report))
	for _, name in pylib.keys(results) do
		if pylib.get(results[name], "verdict") == "fail" then
			return 1
		end
	end
	return 0
end

function paired.main(argv: { string }): number
	local command = argv[1]
	local rest = { table.unpack(argv, 2) }
	if command == "table" then
		local args = pylib.parseArgs(rest, { { name = "report" } })
		print(paired.table(pylib.readJson(args.report)))
		return 0
	elseif command == "run" then
		local args = pylib.parseArgs(rest, {
			{ name = "--neoc", required = true },
			{ name = "--lute", required = true },
			{ name = "--out", required = true },
			{ name = "--pairs", kind = "int", default = 11 },
			{ name = "--case", kind = "append" },
			{ name = "--scratch" },
		})
		if #args.case == 0 then
			args.case = nil
		end
		return paired.run(args)
	end
	error({ usage = "the following arguments are required: command (run, table)" })
end

if pylib.isMain("paired.luau") then
	pylib.exit(paired.main)
end

return paired

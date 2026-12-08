--!nonstrict
-- Rotated trials across any number of runtime binaries: the diagnostic companion of paired.luau.
--
--     scripts/lute.sh run crates/neoc/benchmarks/lute/investigate.luau --runtime NAME=KIND:PATH [--runtime ...] --out FILE [--rounds N] [--case ID ...]
--
-- KIND is `neoc` or `lute` (how the binary is invoked). The first runtime is the baseline: each other runtime's ratio
-- is the median of its per-round ratios to it. Cases are the interpreter probes below plus any workload id from
-- workloads.json. Every case first runs in `mode=check` on every runtime and must print the same output. Each round
-- runs every case once on each runtime; the runtime order rotates by round (two runtimes alternate) and the case order
-- rotates too. paired.luau stays the graded neoc-vs-Lute harness; this one answers "is that Lute binary representative".

local pylib = require("../lib/pylib")
local paired = require("./paired")
local fixtures = require("./fixtures")

local investigate = {}

local PROBES = {
	{ id = "loop-numeric", kind = "warm", script = "loop_numeric.luau", iters = 1, warm = 0 },
	{ id = "loop-tables", kind = "warm", script = "loop_tables.luau", iters = 1, warm = 0 },
}

local function put(t, key, value)
	local mt = getmetatable(t)
	if mt and mt.__order and t[key] == nil then
		table.insert(mt.__order, key)
	end
	t[key] = value
end

function investigate.parse_runtime(text: string)
	local name, rest = string.match(text, "^([^=]*)=(.*)$")
	local kind, path
	if rest then
		kind, path = string.match(rest, "^([^:]*):(.*)$")
	end
	if not name or name == "" or (kind ~= "neoc" and kind ~= "lute") or not path or path == "" then
		error({ usage = `argument --runtime: expected NAME=neoc|lute:PATH, got '{text}'` }, 0)
	end
	if string.find(path, "/", 1, true) then
		-- a path with a directory part is the caller's: the trials run from a scratch directory, so fix it here, once
		path = pylib.resolve(path)
	end
	return { name = name, kind = kind, path = path }
end

--- Outputs and samples are keyed by name: a repeated name would overwrite the first runtime's.
function investigate.reject_duplicates(runtimes)
	local counts, repeated = {}, {}
	for _, r in runtimes do
		counts[r.name] = (counts[r.name] or 0) + 1
		if counts[r.name] == 2 then
			table.insert(repeated, r.name)
		end
	end
	if #repeated > 0 then
		table.sort(repeated)
		error({ systemExit = `each --runtime needs its own NAME; repeated: {table.concat(repeated, ", ")}` }, 0)
	end
end

function investigate.check(workload, runtimes, cwd, env)
	local outputs = {}
	for _, runtime in runtimes do
		local argv = paired.command(runtime.kind, runtime.path, workload.script, paired.script_args(workload, "check"))
		local code, out, err = paired.execute(argv, cwd, env, true)
		if code ~= 0 then
			error(paired.workload_error(`{runtime.name} exited {code}: {string.sub(err, -500)}`), 0)
		end
		outputs[runtime.name] = out
	end
	local first = runtimes[1].name
	for _, runtime in runtimes do
		if not paired.same_output(outputs[first], outputs[runtime.name], pylib.get(workload, "compare") or "bytes") then
			error(paired.workload_error(`output differs between {first} and {runtime.name}`), 0)
		end
	end
end

--- statistics.quantiles(data, n=4) with its default 'exclusive' method.
local function quartiles(sorted: { number }): { number }
	local ld = #sorted
	local m = ld + 1
	local out = {}
	for i = 1, 3 do
		local j = (i * m) // 4
		j = if j < 1 then 1 elseif j > ld - 1 then ld - 1 else j
		local delta = i * m - j * 4
		table.insert(out, (sorted[j] * (4 - delta) + sorted[j + 1] * delta) / 4)
	end
	return out
end

local function num(x)
	return if pylib.isFloat(x) then x.value else x
end

function investigate.stats(values)
	local ordered = {}
	for _, v in values do
		table.insert(ordered, num(v))
	end
	table.sort(ordered)
	local median = pylib.median(ordered)
	local q
	if #ordered >= 2 then
		q = quartiles(ordered)
	else
		q = { median, median, median }
	end
	local spread = pylib.null
	if median ~= 0 then
		spread = pylib.float((ordered[#ordered] - ordered[1]) / median)
	end
	return pylib.ordered({
		median_ns = pylib.float(median),
		min_ns = pylib.float(ordered[1]),
		max_ns = pylib.float(ordered[#ordered]),
		iqr_ns = pylib.float(q[3] - q[1]),
		spread = spread,
	}, { "median_ns", "min_ns", "max_ns", "iqr_ns", "spread" })
end

function investigate.main(argv: { string }): number
	local raw = pylib.parseArgs(argv, {
		{ name = "--runtime", kind = "append", required = true },
		{ name = "--out", required = true },
		{ name = "--rounds", kind = "int", default = 11 },
		{ name = "--case", kind = "append" },
		{ name = "--scratch" },
	})
	local runtimes = {}
	for _, text in raw.runtime do
		table.insert(runtimes, investigate.parse_runtime(text))
	end
	investigate.reject_duplicates(runtimes)
	local args = { out = raw.out, rounds = raw.rounds, case = raw.case, scratch = raw.scratch }

	local manifest = paired.load_manifest()
	local catalogue = {}
	for _, w in PROBES do
		catalogue[w.id] = w
	end
	for _, w in manifest.workloads do
		if w.kind ~= "placeholder" then
			catalogue[w.id] = w
		end
	end
	local ids = {}
	if #args.case > 0 then
		ids = args.case
	else
		for _, w in PROBES do
			table.insert(ids, w.id)
		end
	end
	local cases = {}
	for _, id in ids do
		if catalogue[id] == nil then
			error(`KeyError: '{id}'`, 0)
		end
		table.insert(cases, catalogue[id])
	end
	local env = { NEOC_ALLOW = manifest.allow }
	local versions = pylib.ordered({})
	for _, r in runtimes do
		local ok, result = pcall(pylib.run, { r.path, "--version" })
		put(versions, r.name, if ok then pylib.strip(result.stdout) else "")
	end

	local work = pylib.mkdtemp("neoc-lute-investigate-", args.scratch)
	local results = pylib.ordered({})
	local digests
	local ok, err = pcall(function()
		for _, name in pylib.listdir(paired.HERE .. "/workloads") do
			pylib.copy(paired.HERE .. "/workloads/" .. name, work .. "/" .. name)
		end
		digests = fixtures.write(work)
		for _, case in cases do
			investigate.check(case, runtimes, work, env)
			local samples = pylib.ordered({})
			for _, r in runtimes do
				put(samples, r.name, pylib.array())
			end
			put(results, case.id, pylib.ordered({ samples_ns = samples, order = pylib.array() }, { "samples_ns", "order" }))
		end
		for round_index = 0, args.rounds - 1 do
			local order = paired.rotated(runtimes, round_index)
			for _, case in paired.rotated(cases, round_index) do
				local entry = results[case.id]
				local names = pylib.array()
				for _, runtime in order do
					table.insert(entry.samples_ns[runtime.name], pylib.float(paired.sample(case, runtime.kind, runtime.path, work, env)))
					table.insert(names, runtime.name)
				end
				table.insert(entry.order, names)
			end
			pylib.eprint(`round {round_index + 1}/{args.rounds} done`)
		end
	end)
	pylib.rmtree(work)
	if not ok then
		error(err, 0)
	end

	local base = runtimes[1].name
	for _, case_id in pylib.keys(results) do
		local entry = results[case_id]
		local stats = pylib.ordered({})
		for _, r in runtimes do
			put(stats, r.name, investigate.stats(entry.samples_ns[r.name]))
		end
		put(entry, "stats", stats)
		local ratios = pylib.ordered({})
		for _, r in runtimes do
			if r.name ~= base then
				local per_round = {}
				for i, s in entry.samples_ns[r.name] do
					table.insert(per_round, num(s) / num(entry.samples_ns[base][i]))
				end
				put(ratios, r.name, pylib.float(pylib.median(per_round)))
			end
		end
		put(entry, "ratio_to_" .. base, ratios)
	end

	local runtime_info = pylib.ordered({})
	for _, r in runtimes do
		put(runtime_info, r.name, pylib.ordered({ kind = r.kind, path = r.path }, { "kind", "path" }))
	end
	local report = pylib.ordered({
		provenance = paired.provenance(),
		versions = versions,
		runtimes = runtime_info,
		rounds = args.rounds,
		fixtures = digests,
		cases = results,
	}, { "provenance", "versions", "runtimes", "rounds", "fixtures", "cases" })
	pylib.write(args.out, pylib.dumps(report, { indent = 2 }) .. "\n")

	local names = {}
	for _, r in runtimes do
		table.insert(names, r.name)
	end
	local head = {}
	for _, n in names do
		table.insert(head, `{n} median (min-max, spread)`)
	end
	local ratio_head = {}
	for i = 2, #names do
		table.insert(ratio_head, `{names[i]}/{base}`)
	end
	print("| case | " .. table.concat(head, " | ") .. " | " .. table.concat(ratio_head, " | ") .. " |")
	for _, case_id in pylib.keys(results) do
		local entry = results[case_id]
		local cells = {}
		for _, n in names do
			local s = entry.stats[n]
			table.insert(
				cells,
				`{paired.human(num(s.median_ns))} ({paired.human(num(s.min_ns))}-{paired.human(num(s.max_ns))}, {pylib.percent(num(s.spread), 0)})`
			)
		end
		local ratios = {}
		for i = 2, #names do
			table.insert(ratios, pylib.fixed(num(entry["ratio_to_" .. base][names[i]]), 2))
		end
		print(`| {case_id} | ` .. table.concat(cells, " | ") .. " | " .. table.concat(ratios, " | ") .. " |")
	end
	return 0
end

if pylib.isMain("investigate.luau") then
	pylib.exit(investigate.main)
end

return investigate

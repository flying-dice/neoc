--!nonstrict
-- Benching, the spec, the unit benches, coverage, lint, profiling and the pass-through commands.

return function(K)
	local P = K.path
	local regex = K.regex
	local json = K.json

	local function orNull(value)
		if value == nil then
			return json.null
		end
		return value
	end

	--- Python's round(): halves go to the even neighbour.
	function K.round(value: number): number
		local floor = math.floor(value)
		local diff = value - floor
		if diff < 0.5 then
			return floor
		elseif diff > 0.5 then
			return floor + 1
		end
		return if floor % 2 == 0 then floor else floor + 1
	end

	local function fixed(value: number, digits: number): string
		return string.format("%." .. digits .. "f", value)
	end

	--- What a reference did at one operation across the trials: ("raised", message) when any trial raised or only some
	--- timed it, ("timed", nil), or ("not provided", nil) when it printed nothing for the operation: it lists the
	--- operation with a nil fn (`unsupported`) or leaves it out.
	function K.reference_state(trials, name: string)
		for _, trial in trials do
			if trial.error[name] ~= nil then
				return "raised", trial.error[name]
			end
		end
		local all, any = true, false
		for _, trial in trials do
			if trial.time[name] ~= nil then
				any = true
			else
				all = false
			end
		end
		if all then
			return "timed", nil
		end
		if any then
			return "raised", "timed in some trials and not in others"
		end
		return "not provided", nil
	end

	--- One operation against one measured reference: (report entry, result, reference µs, ratio text, problem), the
	--- problem nil, "warn" (a gated operation over warn_ratio) or "fail" (a gated operation over max_ratio, with a
	--- different result, or that raised). A reference that does not offer the operation is not gated for it (n/a); one that
	--- offers it and raises fails a gated operation.
	function K.judge(name: string, ref, neocRuns, refRuns, gated: boolean, maxRatio: number, warnRatio: number?)
		local state, message = K.reference_state(refRuns, name)
		if state == "not provided" then
			local entry = json.object({ { "gated", false }, { "measured", true }, { "provided", false }, { "result", "n/a: not provided" } })
			return entry, entry.result, "–", "–", nil
		end
		if state == "raised" then
			local entry = json.object({ { "gated", gated }, { "measured", true }, { "provided", true }, { "error", message } })
			if gated then
				entry.result = `FAIL: raised \`{string.sub(message, 1, 60)}\``
				return entry, entry.result, "–", "–", "fail"
			end
			entry.result = `not gated: raised \`{string.sub(message, 1, 60)}\``
			return entry, entry.result, "–", "–", nil
		end
		local function usable(time): boolean
			return type(time) == "number" and time == time and time > 0 and time < math.huge
		end
		local unusable = false
		for index, run in refRuns do
			if not (usable(run.time[name]) and usable(neocRuns[index].time[name])) then
				unusable = true
			end
		end
		if unusable then
			-- a ratio of timings that are zero, negative or not numbers is nothing (0 / 0 is NaN, which would pass)
			local text = "timing is not a positive, finite number"
			local entry = json.object({ { "gated", gated }, { "measured", true }, { "provided", true }, { "error", text } })
			entry.result = if gated then `FAIL: {text}` else `not gated: {text}`
			return entry, entry.result, "–", "–", if gated then "fail" else nil
		end
		local theirs = {}
		local ratios = {}
		for index, run in refRuns do
			table.insert(theirs, run.time[name])
			table.insert(ratios, neocRuns[index].time[name] / run.time[name])
		end
		local ratio = K.median(ratios)
		local same = refRuns[1].check[name] == neocRuns[1].check[name]
		local problems = {}
		if ratio > maxRatio then
			table.insert(problems, `slower than {K.str(maxRatio)}×`)
		end
		if not same then
			table.insert(problems, "results differ")
		end
		local problem = nil
		local result
		if #problems == 0 and gated and warnRatio ~= nil and ratio > warnRatio then
			result, problem = `WARN: slower than {K.str(warnRatio)}×`, "warn"
		elseif #problems == 0 then
			result = if gated then "pass" else "pass (not gated)"
		elseif gated then
			result, problem = "FAIL: " .. table.concat(problems, ", "), "fail"
		else
			result = "not gated: " .. table.concat(problems, ", ")
		end
		local entry = json.object({
			{ "gated", gated },
			{ "measured", true },
			{ "provided", true },
			{ "result", result },
			{ "times", json.array(theirs) },
			{ "ratio", ratio },
			{ "same_result", same },
			{ "their_check", if same then json.null else string.sub(refRuns[1].check[name] or "", 1, 200) },
		})
		if problem == "warn" then
			entry.warned = true
		end
		return entry, result, fixed(K.median(theirs) * 1e6, 1), fixed(ratio, 3), problem
	end

	function K.bench(cfg, args)
		local envs = K.build(cfg)
		local folder = K.stage(cfg)
		local prefix, limits
		if args.unconstrained then
			prefix, limits = {}, {}
		else
			local cpu = args.cpu
			if cpu == nil then
				cpu = math.max(table.unpack(K.sched_getaffinity()))
			end
			prefix = { "taskset", "-c", tostring(cpu), "prlimit", `--data={K.str(args.memory)}`, "--" }
			limits = { pinned_cpu = cpu, data_limit = args.memory }
		end
		local trials = args.trials
		if trials == nil or trials == 0 then
			trials = cfg.bench.trials or 8
		end
		local maxRatio = cfg.bench.max_ratio or 1.0
		local warnRatio = cfg.bench.warn_ratio -- optional: a gated operation over it passes with a warning
		local warnings = {}
		local sides = K.commands(cfg, envs, {})
		local order = K.side_order(cfg, envs)
		local runs = {}
		for _, side in order do
			runs[side] = {}
		end
		for trial = 0, trials - 1 do
			-- Rotate who goes first, so no side always runs on a warmer or cooler machine.
			local shift = trial % #order
			local rotated = {}
			for i = shift + 1, #order do
				table.insert(rotated, order[i])
			end
			for i = 1, shift do
				table.insert(rotated, order[i])
			end
			for _, side in rotated do
				local command, env = sides[side][1], sides[side][2]
				local full = table.clone(prefix)
				K.extend(full, command)
				local out = K.run_side(side, full, { cwd = folder, env = K.env_with(env) })
				table.insert(runs[side], K.parse(out))
			end
		end

		local neocRuns = runs.neoc
		local operations = json.keys(neocRuns[1].time)
		local failed = next(neocRuns[1].error) ~= nil
		for _, name in json.keys(neocRuns[1].error) do
			K.log(`neoc {name} failed: {neocRuns[1].error[name]}`)
		end
		local nothingTimed = #operations == 0
		if nothingTimed then
			-- The operations measured come from the neoc side. Only a reference may legitimately offer none (every
			-- operation is then "not provided"); a neoc side that times nothing would skip every comparison and pass. It
			-- fails like any other failed bench: the reports are written, and `spec` still runs the functional tests.
			failed = true
			K.log(
				"neoc-kit: the neoc side of the bench script timed no operation, so there is nothing to compare with any reference (its operation list is empty, or every operation is unsupported or raised): a neoc bench.lua must give the harness at least one operation that runs"
			)
		end
		local skipped = K.not_measured(cfg)
		local luteSet = {}
		for _, ref in cfg.references do
			if ref.kind == "lute" and skipped[ref.name] == nil then
				luteSet[K._LUTE_VERSIONS[K.lute_binary(cfg, ref)]] = true
			end
		end
		local lutes = K.sorted_keys(luteSet)
		local environment = K.environment(limits, if #lutes > 0 then table.concat(lutes, ", ") else nil)
		local rows = {
			"| operation | reference | neoc + module µs | reference µs | median ratio | result |",
			"|---|---|--:|--:|--:|---|",
		}
		local neocMedian = {}
		local neocInvalid = {} -- operations whose neoc timing is zero, negative or not finite
		for _, name in operations do
			local times = {}
			for _, run in neocRuns do
				local time = run.time[name]
				table.insert(times, time)
				if not (type(time) == "number" and time == time and time > 0 and time < math.huge) then
					neocInvalid[name] = true
				end
			end
			if neocInvalid[name] then
				-- never a number that is not finite in bench.json: the operation is a failure, and the rest still runs
				failed = true
				K.log(`neoc {name} failed: timing is not a positive, finite number`)
			else
				neocMedian[name] = K.median(times)
			end
		end
		local operationPairs = {}
		for _, name in operations do
			local times = {}
			for _, run in neocRuns do
				table.insert(times, run.time[name])
			end
			local perOperation = { { "neoc", json.object({ { "times", json.array(times) } }) } }
			if neocInvalid[name] then
				perOperation = { { "neoc", json.object({ { "error", "timing is not a positive, finite number" } }) } }
			end
			for _, ref in cfg.references do
				local gated = true
				if ref.gate ~= nil then
					gated = table.find(ref.gate, name) ~= nil
				end
				local entry, result, refUs, ratioText
				if skipped[ref.name] ~= nil then
					-- no comparison was made: never a pass, never a failure
					entry = json.object({ { "gated", false }, { "measured", false }, { "result", `NOT MEASURED: {skipped[ref.name]}` } })
					result, refUs, ratioText = "NOT MEASURED", "–", "–"
				else
					local problem
					entry, result, refUs, ratioText, problem = K.judge(name, ref, neocRuns, runs[ref.name], gated, maxRatio, warnRatio)
					failed = failed or problem == "fail"
					if problem == "warn" then
						table.insert(
							warnings,
							`{name} against {ref.name}: {fixed(entry.ratio, 3)}× its time, over the warning bound {K.str(warnRatio)}× (the gate is {K.str(maxRatio)}×)`
						)
					end
				end
				table.insert(perOperation, { ref.name, entry })
				table.insert(rows, `| {name} | {ref.name} | {if neocMedian[name] then fixed(neocMedian[name] * 1e6, 1) else "–"} | {refUs} | {ratioText} | {result} |`)
			end
			table.insert(operationPairs, { name, json.object(perOperation) })
		end
		for _, refName in json.keys(skipped) do
			table.insert(warnings, `reference {refName} NOT MEASURED: {skipped[refName]}; no comparison with it was made`)
		end
		local env = environment
		local conditions = `{env.cpu} ({env.arch}), kernel {env.kernel}`
			.. (if env.docker_desktop then " on Docker Desktop" else "")
			.. (if env.pinned_cpu ~= json.null then `; pinned to CPU {K.str(env.pinned_cpu)}, data ≤ {K.str(math.floor(env.data_limit / 1048576))} MiB` else "; UNCONSTRAINED")
			.. (if env.lute ~= json.null then `; Lute {env.lute}` else "")
			.. `; cgroup cpu.max {K.str(env.cgroup_cpu_max)}, memory.max {K.str(env.cgroup_memory_max)}`
			.. `; {K.str(trials)} rotated trials; ratio = neoc time / reference time, gate ≤ {K.str(maxRatio)}`
			.. (if warnRatio ~= nil then `, warning over {K.str(warnRatio)}` else "")
		local notice = ""
		if nothingTimed then
			notice = "> **NOTHING MEASURED.** The neoc side timed no operation (none was given, or every one was unsupported or raised), so no comparison below was made.\n"
		end
		for _, refName in json.keys(skipped) do
			notice ..= `> **NOT MEASURED: {refName}.** {skipped[refName]}. neoc was not compared with this reference: no row for it below is a comparison, passing or not.\n`
		end
		local table_ = (if notice ~= "" then notice .. "\n" else "") .. table.concat(rows, "\n") .. "\n\n" .. conditions .. "\n\n" .. K.kit():describe() .. "\n"
		local report = json.object({
			{ "kit", K.kit():report() },
			{ "environment", environment },
			{ "trials", trials },
			{ "max_ratio", maxRatio },
			{ "warn_ratio", orNull(warnRatio) },
			{ "not_measured", skipped },
			{ "operations", json.object(operationPairs) },
		})
		K.mkdir_p(cfg.out)
		K.write_text(P.join(cfg.out, "bench.md"), table_)
		K.write_text(P.join(cfg.out, "bench.json"), json.dumps(report, 2) .. "\n")
		K.print(table_)
		for _, warning in warnings do
			K.log(`warning: {warning}`)
			if K.getenv("GITHUB_ACTIONS") == "true" then
				K.print(`::warning title=neoc module kit bench::{warning}`)
			end
		end
		local summary = K.getenv("GITHUB_STEP_SUMMARY")
		if summary ~= nil and summary ~= "" then
			K.append_text(summary, table_)
		end
		return if failed then 1 else 0
	end

	--- The "<operation> against <reference>" pairs the references gate in kit.toml that the bench report has no ratio
	--- for.
	function K.no_ratio(cfg, report)
		local operations = report.operations
		local missing = {}
		local names = json.keys(operations)
		for _, name in names do
			for _, ref in cfg.references do
				local gated = true
				if ref.gate ~= nil then
					gated = table.find(ref.gate, name) ~= nil
				end
				if gated and operations[name][ref.name].ratio == nil then
					table.insert(missing, `{name} against {ref.name}`)
				end
			end
		end
		return missing
	end

	--- Build and bench the release library, then run the module's cucumber spec against it as a black box:
	--- the spec gets this image's neoc, the library's path and the bench report, and builds nothing itself.
	function K.spec(cfg, args)
		local library = P.join(cfg.lib, "module", `neoc-{cfg.name}.so`)
		local env = K.env_with({
			NEOC = K.which(K.NEOC) or K.NEOC,
			SPEC_LIBRARY = library,
			SPEC_CONFIG = cfg.path,
			SPEC_MODULE = cfg.name,
		})
		env.SPEC_BENCH_REPORT = nil -- an inherited report is some other run's: only this run's is passed on
		local benched = 0
		if args.no_bench and args.coverage then
			K.check_pins(cfg)
			cfg.checked = true
		elseif args.no_bench then
			K.build_module(cfg)
		else
			-- The spec reads the report it writes (@kit scenarios); a gate it fails fails spec too, after the spec runs.
			benched = K.bench(cfg, args)
			local report = json.loads(K.read_text(P.join(cfg.out, "bench.json")))
			local missing = K.no_ratio(cfg, report)
			if next(report.operations) == nil then
				-- a neoc side that timed nothing: the bench has failed (below), and has no ratio for any gate
				K.log("spec: the performance scenarios (@kit) are not run, because the neoc side timed no operation (see bench.md); the functional spec runs")
			elseif #missing > 0 then
				-- neoc-module-spec writes one performance scenario for every operation a reference gates in kit.toml and
				-- demands a ratio for each; a reference that does not offer an operation, or was not measured, has none.
				-- The scenarios are not run (the bench's own gates above still decide), and the report says so.
				K.log(
					`spec: the performance scenarios (@kit) are not run, because the bench has no ratio for {table.concat(missing, ", ")} (not provided, not measured or raised: see bench.md)`
				)
			else
				env.SPEC_BENCH_REPORT = P.join(cfg.out, "bench.json")
			end
		end
		local profiles = K.COVERAGE_PROFILES
		if args.coverage then
			-- The library under test is the instrumented one; each neoc process the spec starts writes a profile when it
			-- exits. The spec's own test binary is not instrumented.
			library = K.build_instrumented(cfg)
			K.rmtree(profiles)
			K.mkdir_p(profiles)
			env.SPEC_LIBRARY = library
			env.LLVM_PROFILE_FILE = P.join(profiles, "%p-%m.profraw")
		end
		local project = cfg.project
		local test = cfg.spec.test or "spec"
		K.log(`spec: {test} against {library}`)
		local tested = K.subprocess_run({
			"cargo", "test", "--locked", "--test", test, "--manifest-path", P.join(project, "Cargo.toml"),
			"--target-dir", P.join(K.CACHE, "target", "spec"),
		}, { env = env }).returncode
		if benched ~= 0 then
			K.log("spec: the bench failed a gate or an operation raised (see bench.md)")
		end
		local covered = 0
		if args.coverage then
			local raw = K.glob(profiles, "*.profraw")
			if #raw == 0 then
				K.system_exit(`spec --coverage: no coverage profile was written: no neoc process loaded {library} and exited normally`)
			end
			local merged = P.join(profiles, "spec.profdata")
			local merge = { K.llvm_tool("llvm-profdata"), "merge", "-sparse" }
			K.extend(merge, raw)
			K.extend(merge, { "-o", merged })
			K.run(merge)
			local llvmCov = { `-instr-profile={merged}`, `-ignore-filename-regex={K.COVERAGE_IGNORE}`, library }
			local exportCommand = { K.llvm_tool("llvm-cov"), "export", "-summary-only" }
			K.extend(exportCommand, llvmCov)
			local summary = json.loads(K.subprocess_run(exportCommand, { capture_output = true, check = true }).stdout)
			local showCommand = { K.llvm_tool("llvm-cov"), "show", "-show-instantiations", "-use-color=false" }
			K.extend(showCommand, llvmCov)
			local shown = K.subprocess_run(showCommand, { capture_output = true, check = true }).stdout
			covered = K.coverage_report(cfg, summary, shown, `feature coverage ({#raw} neoc processes)`, "coverage-features")
		end
		if tested ~= 0 then
			return tested
		end
		if benched ~= 0 then
			return benched
		end
		return covered
	end

	--- The module's gungraun unit benches: instruction counts per function, with Luau embedded (the
	--- module's default `module` feature off). gungraun keeps its baselines in the cache volume.
	function K.units(cfg, rest)
		K.check_pins(cfg, true)
		local project = cfg.project
		local benchName = cfg.bench.units or "units"
		-- Docker's default seccomp profile refuses setarch, which gungraun uses to disable ASLR. Instruction
		-- counts hardly depend on it; with --privileged, pass -e GUNGRAUN_ALLOW_ASLR=no to disable it anyway.
		local env = K.env_with({})
		if env.GUNGRAUN_ALLOW_ASLR == nil then
			env.GUNGRAUN_ALLOW_ASLR = "yes"
		end
		local command = {
			"cargo", "bench", "--locked", "--no-default-features", "--bench", benchName,
			"--manifest-path", P.join(project, "Cargo.toml"), "--target-dir", P.join(K.CACHE, "target", "units"), "--",
		}
		K.extend(command, rest)
		return K.subprocess_run(command, { env = env }).returncode
	end

	--- The module's Rust unit tests in-process, with Luau embedded (its default `module` feature off, as for the unit
	--- benches), measured by cargo llvm-cov: 100% of src/ lines or fail.
	function K.coverage_units(cfg, rest)
		K.check_pins(cfg)
		local manifest = { "--manifest-path", P.join(cfg.project, "Cargo.toml") }
		-- cargo llvm-cov takes no --target-dir; it builds in $CARGO_TARGET_DIR/llvm-cov-target
		local env = K.env_with({ CARGO_TARGET_DIR = P.join(K.CACHE, "target", "coverage-units") })
		-- The target lives in the cache volume, shared by every run: drop the profiles of earlier runs (an earlier version
		-- of the module, with files since renamed or removed), so the report is this run's alone.
		local clean = { "cargo", "llvm-cov", "clean", "--workspace" }
		K.extend(clean, manifest)
		K.subprocess_run(clean, { env = env, check = true })
		local command = { "cargo", "llvm-cov", "--no-report", "--locked", "--no-default-features", "--lib" }
		K.extend(command, manifest)
		K.extend(command, rest)
		local tested = K.subprocess_run(command, { env = env }).returncode
		if tested ~= 0 then
			K.log("coverage-units: the unit tests failed, so there is no coverage to report")
			return tested
		end

		local function report(...)
			local reportCommand = { "cargo", "llvm-cov", "report" }
			K.extend(reportCommand, manifest)
			K.extend(reportCommand, { "--ignore-filename-regex", K.COVERAGE_IGNORE })
			K.extend(reportCommand, { ... })
			return K.subprocess_run(reportCommand, { env = env, capture_output = true, check = true }).stdout
		end

		local summary = json.loads(report("--json", "--summary-only"))
		local shown = report("--text", "--show-instantiations")
		return K.coverage_report(cfg, summary, shown, "unit coverage", "coverage-units")
	end

	--- The module's style, the same for every module: rustfmt's default style (`cargo fmt --check`) and clippy with
	--- warnings as errors, on every target with Luau embedded and on the shipped library.
	function K.lint(cfg)
		K.check_pins(cfg)
		local manifest = { "--manifest-path", P.join(cfg.project, "Cargo.toml") }
		local env = K.env_with({ CARGO_TARGET_DIR = P.join(K.CACHE, "target", "lint") })
		env.RUSTFLAGS = nil -- it would replace .cargo/config.toml's rustflags
		local commands = {
			{ "cargo", "fmt", "--check" },
			{ "cargo", "clippy", "--locked", "--all-targets", "--no-default-features" },
			{ "cargo", "clippy", "--locked", "--lib" },
		}
		local failed = {}
		for index, command in commands do
			K.extend(command, manifest)
			if index > 1 then
				K.extend(command, { "--", "-D", "warnings" })
			end
			if K.subprocess_run(command, { env = env }).returncode ~= 0 then
				table.insert(failed, command)
			end
		end
		for _, command in failed do
			K.log(`lint: failed: {table.concat(command, " ")}`)
		end
		return if #failed > 0 then 1 else 0
	end

	local COST_LINE = regex.compile([=[\s*([\d,]+) \([ \d.]+%\)\s+(.*?)(?: \[([^\]]+)\])?$]=])
	local TICK = regex.compile([['\d+$]])

	--- Instructions per call spent in each function itself: its count over `calls` calls minus its count
	--- with none, so start-up and warm-up cancel out.
	function K.function_costs(nFile: string, zeroFile: string, calls: number)
		local function selfcost(path: string)
			local out = K.subprocess_run(
				{ "callgrind_annotate", "--inclusive=no", "--threshold=100", path },
				{ capture_output = true, check = true }
			).stdout
			local costs = {}
			for _, line in K.splitlines(out) do
				local match = COST_LINE:match(line)
				if match and not string.find(line, "PROGRAM TOTALS", 1, true) then
					local after = select(2, K.partition(match[2], ":"))
					local name = TICK:sub(if after ~= nil then after else match[2], function()
						return ""
					end)
					local where = if match[3] then P.basename(match[3]) else "?"
					local key = `{name} [{where}]`
					costs[key] = (costs[key] or 0) + tonumber((string.gsub(match[1], ",", "")))
				end
			end
			return costs
		end
		local n, zero = selfcost(nFile), selfcost(zeroFile)
		local perCall = {}
		for key in n do
			perCall[key] = ((n[key] or 0) - (zero[key] or 0)) / calls
		end
		for key in zero do
			perCall[key] = ((n[key] or 0) - (zero[key] or 0)) / calls
		end
		local ranked = {}
		for key, value in perCall do
			if value > 0 then
				table.insert(ranked, { value, key })
			end
		end
		table.sort(ranked, function(a, b)
			if a[1] ~= b[1] then
				return a[1] > b[1]
			end
			return a[2] > b[2]
		end)
		local out = {}
		for index = 1, math.min(25, #ranked) do
			table.insert(out, json.object({ { "function", ranked[index][2] }, { "instructions_per_call", K.round(ranked[index][1]) } }))
		end
		return json.array(out)
	end

	local function signed(value: number, digits: number): string
		return string.format("%+." .. digits .. "f", value)
	end

	local function commaFixed(value: number, digits: number): string
		return K.commas(string.format("%." .. digits .. "f", value))
	end

	function K.compare(cfg, operation: string, summary, baseline: string, order)
		local path = P.join(cfg.out, "baselines", baseline, `{operation}.profile.json`)
		if not P.is_file(path) then
			K.system_exit(`no baseline {baseline} for {operation}: run profile {operation} --save-baseline {baseline}`)
		end
		local old = json.loads(K.read_text(path))
		local lines = { `\n{operation} against baseline {baseline} (instructions per call):` }
		for _, side in order or json.keys(summary) do
			local now = summary[side]
			local before = old[side]
			if now.instructions_per_call == nil or before == nil or before.instructions_per_call == nil then
				continue
			end
			local was, after = before.instructions_per_call, now.instructions_per_call
			local delta = (after - was) / was * 100
			table.insert(lines, `  {side}: {commaFixed(was, 0)} -> {commaFixed(after, 0)} ({signed(delta, 1)}%)`)
			local previous = {}
			for _, f in before["functions"] or {} do
				previous[f["function"]] = f.instructions_per_call
			end
			local changes = {}
			for index, f in now["functions"] or {} do
				table.insert(changes, { f.instructions_per_call - (previous[f["function"]] or 0), f["function"], index })
			end
			table.sort(changes, function(a, b)
				local x, y = math.abs(a[1]), math.abs(b[1])
				if x ~= y then
					return x > y
				end
				return a[3] < b[3]
			end)
			for index = 1, math.min(8, #changes) do
				local change = changes[index]
				if change[1] ~= 0 then
					local sign = if change[1] > 0 then "+" else "-"
					table.insert(lines, `      {sign}{K.commas(string.format("%d", math.abs(change[1])))}  {string.sub(change[2], 1, 110)}`)
				end
			end
		end
		local report = table.concat(lines, "\n") .. "\n"
		K.print(report)
		K.write_text(P.join(cfg.out, `{operation}.compare-{baseline}.txt`), report)
	end

	function K.instructions(path: string): number
		for _, line in K.splitlines(K.read_text(path) or "") do
			if K.startswith(line, "summary:") or K.startswith(line, "totals:") then
				return math.floor(tonumber(K.words(line)[2]))
			end
		end
		K.system_exit(`no totals in {path}`)
	end

	local function shellWords(words): string
		local quoted = {}
		for _, word in words do
			table.insert(quoted, K.shell_quote(word))
		end
		return table.concat(quoted, " ")
	end

	function K.profile(cfg, args)
		local chosen
		if args.side == "all" then
			chosen = { "neoc" }
			for _, ref in cfg.references do
				table.insert(chosen, ref.name)
			end
		else
			chosen = { args.side }
			if args.side ~= "neoc" then
				cfg:reference(args.side)
			end
		end
		local only = {}
		for _, side in chosen do
			only[side] = true
		end
		local envs = K.build(cfg, only)
		local folder = K.stage(cfg)
		K.mkdir_p(cfg.out)
		local summary = {}
		local summaryOrder = {}
		for _, side in chosen do
			local stem = P.join(cfg.out, `{args.operation}.{side}`)

			local function command(iterations)
				local options = { `only={args.operation}`, `iterations={K.str(iterations)}`, "warmups=3", "check=false" }
				local single = K.commands(cfg, { [side] = envs[side] }, options)
				return single[side][1], single[side][2]
			end

			-- Instructions per call: the difference between N calls and none, so start-up and
			-- warm-up cancel out. Deterministic, so it shows a 1% change that timing cannot.
			local counts = {}
			local skippedSide = false
			table.insert(summaryOrder, side)
			for _, iterations in { 0, args.iterations } do
				local cmd, env = command(iterations)
				local out = `{stem}.{K.str(iterations)}.callgrind`
				K.log("+ valgrind --tool=callgrind " .. table.concat(cmd, " "))
				local valgrind = { "valgrind", "--tool=callgrind", "--quiet", `--callgrind-out-file={out}` }
				K.extend(valgrind, cmd)
				local printed = K.run_side(side, valgrind, { cwd = folder, env = K.env_with(env) })
				local outcome = K.parse(printed)
				if next(outcome.unsupported) ~= nil or next(outcome.error) ~= nil then
					K.remove_file(out)
					summary[side] = json.object({ { "skipped", outcome.error[args.operation] or "not provided" } })
					skippedSide = true
					break
				end
				counts[iterations] = K.instructions(out)
			end
			if skippedSide then
				K.log(`{side}: {args.operation} skipped ({summary[side].skipped})`)
				continue
			end
			local perCall = (counts[args.iterations] - counts[0]) / args.iterations
			local functions = K.function_costs(`{stem}.{K.str(args.iterations)}.callgrind`, `{stem}.0.callgrind`, args.iterations)
			local annotated = K.subprocess_run(
				{ "callgrind_annotate", "--inclusive=yes", "--threshold=99", `{stem}.{K.str(args.iterations)}.callgrind` },
				{ capture_output = true, check = true }
			).stdout
			K.write_text(`{stem}.callgrind.txt`, annotated)
			K.remove_file(`{stem}.0.callgrind`)
			K.subprocess_run({ "mv", `{stem}.{K.str(args.iterations)}.callgrind`, `{stem}.callgrind` }, { check = true })
			local entry = {
				{ "instructions_per_call", perCall },
				{ "functions", functions },
				{ "callgrind", `{stem}.callgrind` },
				{ "annotated", `{stem}.callgrind.txt` },
			}
			if args.perf then
				local cmd, env = command(args.iterations * 20)
				local data = `{stem}.perf.data`
				local perf = { "perf", "record", "-q", "-F", "4999", "-g", "-o", data, "--" }
				K.extend(perf, cmd)
				K.log("+ " .. table.concat(perf, " "))
				K.subprocess_run(
					{ "sh", "-c", shellWords(perf) .. " >/dev/null" },
					{ cwd = folder, env = K.env_with(env), check = true }
				)
				local script = `{stem}.perf.script`
				K.subprocess_run(
					{ "sh", "-c", `perf script -i {K.shell_quote(data)} > {K.shell_quote(script)}` },
					{ check = true }
				)
				K.subprocess_run(
					{ "sh", "-c", `inferno-collapse-perf < {K.shell_quote(script)} > {K.shell_quote(stem .. ".folded")}` },
					{ check = true }
				)
				local title = `{args.operation} ({side})`
				K.subprocess_run({
					"sh", "-c",
					`inferno-flamegraph --title {K.shell_quote(title)} < {K.shell_quote(stem .. ".folded")} > {K.shell_quote(stem .. ".svg")}`,
				}, { check = true })
				K.remove_file(script)
				table.insert(entry, { "folded", `{stem}.folded` })
				table.insert(entry, { "flamegraph", `{stem}.svg` })
			end
			summary[side] = json.object(entry)
			K.log(`{side}: {commaFixed(perCall, 0)} instructions per {args.operation}`)
		end
		local pairsList = {}
		for _, side in summaryOrder do
			if summary[side] ~= nil then
				table.insert(pairsList, { side, summary[side] })
			end
		end
		local dumped = json.dumps(json.object(pairsList), 2) .. "\n"
		K.write_text(P.join(cfg.out, `{args.operation}.profile.json`), dumped)
		for _, side in summaryOrder do
			local data = summary[side]
			if data ~= nil and data["functions"] ~= nil then
				K.log(`\n{side}: {commaFixed(data.instructions_per_call, 0)} instructions per {args.operation}; most per call:`)
				for index = 1, math.min(10, #data["functions"]) do
					local f = data["functions"][index]
					K.log(`  {string.format("%10s", K.commas(string.format("%d", f.instructions_per_call)))}  {string.sub(f["function"], 1, 110)}`)
				end
			end
		end
		if args.save_baseline then
			local baselineFolder = P.join(cfg.out, "baselines", args.save_baseline)
			K.mkdir_p(baselineFolder)
			K.write_text(P.join(baselineFolder, `{args.operation}.profile.json`), dumped)
			K.log(`saved baseline {args.save_baseline} for {args.operation}`)
		end
		if args.baseline then
			K.compare(cfg, args.operation, summary, args.baseline, summaryOrder)
		end
		return 0
	end

	function K.passthrough(cfg, tool: string, rest)
		if tool == "neoc" then
			K.build_module(cfg)
			K.log(`kit: a script requires the module through an alias to {K.module_alias_target(cfg)} in its .luaurc`)
			local argv = { K.NEOC }
			K.extend(argv, rest)
			return K.execvp(K.NEOC, argv)
		end
		if tool == "lute" then
			local ref = { name = "lute" }
			for _, candidate in cfg.references do
				if candidate.kind == "lute" then
					ref = candidate
					break
				end
			end
			local binary = K.lute_binary(cfg, ref, false) -- it only runs a script, which any pinned Lute can
			local argv = { binary }
			K.extend(argv, rest)
			return K.execvp(binary, argv)
		end
		local named = K.getenv("KIT_REFERENCE")
		local ref = if named ~= nil then cfg:reference(named) else cfg.references[1]
		for key, value in K.build_reference(cfg, ref) do
			K.environ[key] = value
		end
		local binary = if tool == "luajit" then K.LUAJIT else K.RESTY
		local argv = { binary }
		K.extend(argv, rest)
		return K.execvp(binary, argv)
	end
end

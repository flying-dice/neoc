--!nonstrict
-- The small steps of .github/workflows/performance-matrix.yml that were inline Python:
--
--   scripts/lute.sh run crates/neocloud/benchmarks/features/matrix_ci.luau lanes      choose the lanes (SUITE, MODE, TEST_FILTER)
--   scripts/lute.sh run crates/neocloud/benchmarks/features/matrix_ci.luau run-json   write $RUNNER_TEMP/perf/run.json
--   scripts/lute.sh run crates/neocloud/benchmarks/features/matrix_ci.luau summary    summarize one feature lane's gate

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local matrix_ci = {}

local LANES = { "modules", "platform", "neoc", "neoc-host", "neocloud-api", "neocloud-ui", "neocloud-embedded", "neocloud-offline", "embedding" }
local FEATURES = { "neoc", "neoc-host", "neocloud-api", "neocloud-ui", "neocloud-embedded", "neocloud-offline", "embedding" }

local function refuse(message: string)
	error({ systemExit = message }, 0)
end

local function append(path: string, text: string)
	local existing = if pylib.exists(path) then pylib.read(path) else ""
	pylib.write(path, existing .. text)
end

function matrix_ci.lanes(env: (string) -> string?)
	local selected = env("SUITE") or ""
	local mode = env("MODE") or ""
	local filter = env("TEST_FILTER") or ""
	local lanes = LANES
	if mode == "probe" then
		if not pylib.contains(LANES, selected) or selected == "modules" or selected == "platform" or pylib.strip(filter) == "" then
			refuse("Probe mode needs one feature suite and a nonempty pytest -k expression")
		end
	elseif filter ~= "" then
		refuse("Test filters are supported only in probe mode")
	end
	if selected == "inventory" then
		lanes = {}
	elseif selected == "features" then
		lanes = FEATURES
	elseif selected ~= "all" then
		lanes = { selected }
	end
	return pylib.dumps(pylib.array(table.clone(lanes)))
end

function matrix_ci.run_json(env: (string) -> string?): string
	return pylib.dumps(pylib.ordered({ mode = env("MODE"), run = env("GITHUB_RUN_ID"), sha = env("GITHUB_SHA") }, { "mode", "run", "sha" }))
end

--- The step summary of one feature lane, or "" when the lane wrote no gate.
function matrix_ci.summary(env: (string) -> string?, cpuinfo: string, references: string): string
	local suite = env("SUITE")
	local result = pylib.join(env("RUNNER_TEMP"), "perf", suite)
	if not pylib.isFile(result .. "/gate.json") then
		return ""
	end
	local gate = pylib.readJson(result .. "/gate.json")
	local cpu = string.match(cpuinfo, "\nmodel name%s*:%s*([^\n]+)") or string.match(cpuinfo, "^model name%s*:%s*([^\n]+)")
	local receipt = `{references}/{suite}.source.json`
	local out = { `## {suite} — {if gate.passed then "passed" else "failed"}\n` }
	if cpu then
		table.insert(out, `\nCandidate CPU: {pylib.strip(cpu)}\n`)
	end
	if pylib.isFile(receipt) then
		local reference = pylib.readJson(receipt)
		local hardware = pylib.get(reference, "runner_hardware") or {}
		table.insert(out, `\nReference CPU: {pylib.get(hardware, "cpu_model") or "see calibration artifact"}\n`)
	end
	if #gate.problems > 0 then
		table.insert(out, "\nFirst 20 findings (the artifact contains all findings):\n\n")
		for i, problem in gate.problems do
			if i > 20 then
				break
			end
			table.insert(out, `- {problem}\n`)
		end
	end
	return table.concat(out)
end

local function main(argv: { string }): number
	local command = argv[1]
	if command == "lanes" then
		append(pylib.env("GITHUB_OUTPUT"), "lanes=" .. matrix_ci.lanes(pylib.env) .. "\n")
	elseif command == "run-json" then
		pylib.write(pylib.join(pylib.env("RUNNER_TEMP"), "perf/run.json"), matrix_ci.run_json(pylib.env))
	elseif command == "summary" then
		local text = matrix_ci.summary(pylib.env, pylib.read("/proc/cpuinfo"), "crates/neocloud/benchmarks/features/references")
		if text ~= "" then
			append(pylib.env("GITHUB_STEP_SUMMARY"), text)
		end
	else
		error({ usage = "expected one of: lanes, run-json, summary" })
	end
	return 0
end

if pylib.isMain("matrix_ci.luau") then
	pylib.exit(main)
end

return matrix_ci

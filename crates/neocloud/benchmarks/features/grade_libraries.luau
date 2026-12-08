--!nonstrict
-- Grade the two library gates and identify when a hosted runner needs a same-machine control.
--
--   scripts/lute.sh run crates/neocloud/benchmarks/features/grade_libraries.luau CANDIDATE REFERENCES [--plan FILE] [--replay DIR]

local pylib = require("../../../neoc/benchmarks/lib/pylib")
local cli_cases = require("./cli_cases")
local ratio_lanes = require("./ratio_lanes")
local paired = require("../../../neoc/benchmarks/openresty/paired")

local grade_libraries = {}

local function read(path)
	return pylib.readJson(path)
end

function grade_libraries.compare(candidate, baseline)
	return pylib.ordered({
		cli = cli_cases.grade(baseline.cli, candidate.cli, 0.15, 1000000),
		modules = paired.grade(candidate.modules, baseline.modules),
	}, { "cli", "modules" })
end

local function any_contains(rows, text: string): boolean
	for _, row in rows do
		if string.find(row, text, 1, true) then
			return true
		end
	end
	return false
end

--- Only replay unchanged workloads, limits and OpenResty builds with evidence of control drift.
function grade_libraries.source_for_replay(candidate, reference, problems)
	local current, old = candidate.modules, reference.modules
	local cpu = current.runner.cpu_model ~= old.runner.cpu_model
	local drift = any_contains(problems.modules, "OpenResty control moved")
	if not (cpu or drift) or old.runner.profile ~= "github-hosted-ubuntu-24.04-x64" then
		return nil
	end
	for _, key in { "control", "rounds", "topology_profile", "schema" } do
		if not pylib.equal(current[key], old[key]) then
			return nil
		end
	end
	local function workload(report)
		local result = {}
		for _, section in { "cases", "neoc_only" } do
			local fixtures = {}
			for name, row in report[section] or {} do
				fixtures[name] = row.fixture
			end
			result[section] = fixtures
		end
		return result
	end
	for _, lane in { "modules", "cli" } do
		if not pylib.equal(workload(candidate[lane]), workload(reference[lane])) then
			return nil
		end
	end
	for _, spec in { { "modules", "runner" }, { "cli", "environment" } } do
		local lane, key = spec[1], spec[2]
		local past = pylib.deepcopy(reference[lane][key])
		local now = pylib.deepcopy(candidate[lane][key])
		past.cpu_model = nil
		now.cpu_model = nil
		-- the Luau CLI tool writes no `python` field, so a pre-port reference's is ignored (as in cli_cases.grade)
		past.python = nil
		now.python = nil
		if not pylib.equal(now, past) then
			return nil
		end
	end
	local sha = old.source
	if not string.match(sha, "^" .. string.rep("[0-9a-f]", 40) .. "$") or sha ~= reference.cli.source then
		error("a same-runner replay requires the same immutable source in both references", 0)
	end
	return sha
end

function grade_libraries.measured(directory)
	return pylib.ordered({
		modules = read(directory .. "/modules.json"),
		cli = read(directory .. "/cli/baseline.json"),
	}, { "modules", "cli" })
end

function grade_libraries.accepted(directory, lane)
	local encoded = pylib.read(directory .. "/" .. lane .. ".json")
	local report = pylib.loads(encoded)
	local receipt = read(directory .. "/" .. lane .. ".source.json")
	if receipt.source ~= report.source or receipt.snapshot_sha256 ~= pylib.sha256(encoded) then
		error(`{lane}: calibration receipt does not match the accepted report`, 0)
	end
	return report
end

function grade_libraries.validate_replay(sample, replay, source)
	local bad = not source
	if source then
		for _, row in replay do
			if row.source ~= source then
				bad = true
			end
		end
	end
	if bad then
		error("replay source does not match required calibration", 0)
	end
	local candidate, control = sample.modules, replay.modules
	for _, key in { "repository", "run_id", "attempt", "openresty_image_id" } do
		if pylib.isNull(candidate[key]) or candidate[key] == "" or candidate[key] == false or not pylib.equal(candidate[key], control[key]) then
			error(`replay must share the candidate's {key}`, 0)
		end
	end
	if not pylib.equal(candidate.topology, control.topology) then
		error("replay used different backing services", 0)
	end
	if sample.cli.openresty_image_id ~= replay.cli.openresty_image_id then
		error("replay used a different OpenResty CLI image", 0)
	end
end

local function main(argv)
	local args = pylib.parseArgs(argv, {
		{ name = "candidate" },
		{ name = "references" },
		{ name = "--plan" },
		{ name = "--replay" },
	})
	local sample = grade_libraries.measured(args.candidate)
	local references = pylib.ordered({
		modules = grade_libraries.accepted(args.references, "modules"),
		cli = grade_libraries.accepted(args.references, "cli"),
	}, { "modules", "cli" })
	local historical = grade_libraries.compare(sample, references)
	local source = grade_libraries.source_for_replay(sample, references, historical)
	if args.plan then
		local previous = if pylib.isFile(args.plan) then pylib.read(args.plan) else ""
		pylib.write(args.plan, previous .. `source={source or ""}\n`)
		if source then
			print(`Hosted CPU or OpenResty control changed. Replaying accepted revision {source} on this runner.`)
		end
		return 0
	end
	local problems = historical
	if args.replay then
		local replay = grade_libraries.measured(args.replay)
		grade_libraries.validate_replay(sample, replay, source)
		problems = grade_libraries.compare(sample, replay)
	elseif source then
		error("this runner needs its accepted revision replay before grading", 0)
	end
	local control_drift = any_contains(problems.modules, "OpenResty control moved")
		or any_contains(problems.cli, "openresty median changed")
	-- The criterion, independent of any self-baseline: each paired workload against the OpenResty reference.
	local ratios = pylib.ordered({ cli = ratio_lanes.grade("cli", ratio_lanes.cli_ratios(sample.cli)) }, { "cli" })
	if not paired.bad_report(sample.modules) then
		ratios.modules = ratio_lanes.grade("modules", ratio_lanes.modules_ratios(sample.modules))
		pylib.ordered(ratios, { "cli", "modules" })
	end
	local ratio_problems = {}
	local any_ratio = false
	for _, lane in pylib.keys(ratios) do
		ratio_problems[lane] = ratio_lanes.ratio_gate.problems(ratios[lane])
		any_ratio = any_ratio or #ratio_problems[lane] > 0
	end
	local any_problem = false
	for _, messages in problems do
		any_problem = any_problem or #messages > 0
	end
	local status = if control_drift then "control_drift" elseif any_problem then "regression" elseif any_ratio then "ratio" else "pass"
	local merged = pylib.ordered({}, {})
	local order = {}
	for _, lane in pylib.keys(problems) do
		local messages = pylib.array({})
		for _, message in problems[lane] do
			table.insert(messages, message)
		end
		for _, message in ratio_problems[lane] or {} do
			table.insert(messages, message)
		end
		merged[lane] = messages
		table.insert(order, lane)
	end
	pylib.ordered(merged, order)
	local result = pylib.ordered({
		passed = status == "pass",
		status = status,
		historical_comparison = historical,
		replayed_source = if source then source else pylib.null,
		problems = merged,
		ratio = ratios,
	}, { "passed", "status", "historical_comparison", "replayed_source", "problems", "ratio" })
	pylib.write(args.candidate .. "/gate.json", pylib.dumps(result, { indent = 2 }) .. "\n")
	for _, lane in order do
		for _, message in merged[lane] do
			print(`{lane}: {message}`)
		end
	end
	return if result.passed then 0 else 1
end

if pylib.isMain("grade_libraries.luau") then
	pylib.exit(main)
end

return grade_libraries

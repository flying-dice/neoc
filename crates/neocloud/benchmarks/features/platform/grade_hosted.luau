--!nonstrict
-- Grade hosted platform trials, replaying an immutable reference when necessary.
--
--   scripts/lute.sh run crates/neocloud/benchmarks/features/platform/grade_hosted.luau CANDIDATE REFERENCE [--plan FILE] [--replay DIR]

local pylib = require("../../../../neoc/benchmarks/lib/pylib")
local measure = require("./measure")
local ratio_lanes = require("../ratio_lanes")

local grade_hosted = {}

grade_hosted.HOSTED_PROFILE = "github-hosted-ubuntu-24.04-x64"
local HOSTED_PROFILE = grade_hosted.HOSTED_PROFILE

--- `{**base, **overrides}`: base's keys in their order, then new keys in the order given.
local function merged(base, overrides, order)
	local out, keys = {}, {}
	for _, key in pylib.keys(base) do
		out[key] = base[key]
		table.insert(keys, key)
	end
	for _, key in order do
		if base[key] == nil then
			table.insert(keys, key)
		end
		out[key] = overrides[key]
	end
	return pylib.ordered(out, keys)
end

local function without(env, key)
	local copy = pylib.deepcopy(env)
	copy[key] = nil
	return copy
end

function grade_hosted.compare_platform(current, accepted)
	local runner_before, runner_after = pylib.deepcopy(accepted.environment), pylib.deepcopy(current.environment)
	local cpu_before = pylib.get(runner_before, "cpu_model")
	local cpu_after = pylib.get(runner_after, "cpu_model")
	runner_before = without(runner_before, "cpu_model")
	runner_after = without(runner_after, "cpu_model")
	local result = pylib.ordered({
		configuration = pylib.array({}),
		cpu_model_changed = cpu_before ~= cpu_after,
		openresty_drift = pylib.array({}),
		neocloud_regressions = pylib.array({}),
	}, { "configuration", "cpu_model_changed", "openresty_drift", "neocloud_regressions" })
	for _, field in { "schema", "rounds", "selection" } do
		if not pylib.equal(current[field], accepted[field]) then
			table.insert(result.configuration, `incompatible {field}`)
		end
	end
	if not pylib.equal(runner_before, runner_after) then
		table.insert(result.configuration, "incompatible platform fixture or runner configuration")
	end
	if #result.configuration > 0 then
		return result
	end

	-- Render historical metric differences while keeping the recorded hosts intact.
	local comparable = merged(current, { environment = accepted.environment }, { "environment" })
	for _, problem in measure.grade(accepted, comparable, 0.15) do
		local head, rest = string.match(problem, "^([^/]*)/(.*)$")
		local side = if rest then pylib.split(rest, "/")[1] else nil
		if head and (side == "openresty" or side == "neocloud") then
			local field = if side == "openresty" then "openresty_drift" else "neocloud_regressions"
			table.insert(result[field], problem)
		else
			table.insert(result.configuration, problem)
		end
	end
	return result
end

function grade_hosted.decision(current, accepted, replay)
	local order = { "status", "replay_source", "same_runner", "problems" }
	local function base()
		return pylib.ordered({
			status = "incompatible",
			replay_source = pylib.null,
			same_runner = pylib.null,
			problems = pylib.array({}),
		}, order)
	end
	local result = base()
	local function with(overrides, keys)
		return merged(result, overrides, keys)
	end
	if not (measure.valid_report(current) and measure.valid_report(accepted)) then
		return with(
			{ status = "invalid_sample", problems = pylib.array({ "incomplete or failed platform samples" }) },
			{ "status", "problems" }
		)
	end
	local historical = grade_hosted.compare_platform(current, accepted)
	result.historical = historical
	pylib.ordered(result, { "status", "replay_source", "same_runner", "problems", "historical" })
	if #historical.configuration > 0 then
		return with({ problems = historical.configuration }, { "problems" })
	end
	local observed = historical
	if historical.cpu_model_changed or #historical.openresty_drift > 0 then
		local source = accepted.source
		if
			accepted.environment.runner ~= HOSTED_PROFILE
			or not string.match(source, "^" .. string.rep("[0-9a-f]", 40) .. "$")
		then
			return with({ problems = pylib.array({ "replay requires an immutable, accepted hosted revision" }) }, { "problems" })
		end
		result.replay_source = source
		if replay == nil then
			return with({ status = "replay_required" }, { "status" })
		end
		if replay.source ~= source or not measure.valid_report(replay) then
			return with(
				{ status = "invalid_replay", problems = pylib.array({ "missing or incorrect accepted revision" }) },
				{ "status", "problems" }
			)
		end
		observed = grade_hosted.compare_platform(current, replay)
		if #observed.configuration > 0 or observed.cpu_model_changed then
			return with(
				{
					status = "invalid_replay",
					problems = pylib.array({ "replay differs from the candidate workload or runner" }),
				},
				{ "status", "problems" }
			)
		end
		result.same_runner = observed
	elseif replay ~= nil then
		return with(
			{ status = "invalid_replay", problems = pylib.array({ "the historical control is comparable" }) },
			{ "status", "problems" }
		)
	end
	if #observed.openresty_drift > 0 then
		return with({ status = "control_drift", problems = observed.openresty_drift }, { "status", "problems" })
	end
	if #observed.neocloud_regressions > 0 then
		return with({ status = "regression", problems = observed.neocloud_regressions }, { "status", "problems" })
	end
	-- The criterion, independent of the self-baseline above: each paired workload against the OpenResty reference.
	local ratios = ratio_lanes.grade("platform", ratio_lanes.platform_ratios(current))
	result.ratio = ratios
	pylib.ordered(result, { "status", "replay_source", "same_runner", "problems", "historical", "ratio" })
	local problems = ratio_lanes.ratio_gate.problems(ratios)
	if #problems > 0 then
		return with({ status = "ratio", problems = problems }, { "status", "problems" })
	end
	return with({ status = "pass" }, { "status" })
end

local function read(path)
	return pylib.readJson(path)
end

function grade_hosted.control_images(directory)
	local log = pylib.read(directory .. "/provenance.txt")
	local images = {}
	for _, line in pylib.splitlines(log) do
		local name, run = string.match(line, "^(%a+) sha256:([%w_]*)")
		if (name == "openresty" or name == "postgres") and #run == 64 and string.match(run, "^[0-9a-f]+$") then
			images[name] = "sha256:" .. run
		end
	end
	if images.openresty == nil or images.postgres == nil then
		error("incomplete platform control image provenance", 0)
	end
	return images
end

function grade_hosted.verify_replay_host(candidate, replay)
	local first = pylib.read(candidate .. "/runner.txt")
	local second = pylib.read(replay .. "/runner.txt")
	local lines = pylib.splitlines(first)
	local complete = #lines == 4
	for _, line in lines do
		complete = complete and line ~= ""
	end
	if not complete or first ~= second then
		error("candidate and replay must run in the same GitHub job", 0)
	end
	if not pylib.equal(grade_hosted.control_images(candidate), grade_hosted.control_images(replay)) then
		error("candidate and replay used different control images", 0)
	end
end

local function main(argv)
	local args = pylib.parseArgs(argv, {
		{ name = "candidate" },
		{ name = "reference" },
		{ name = "--plan" },
		{ name = "--replay" },
	})
	if args.plan and args.replay then
		error({ usage = "plan before collecting the replay" }, 0)
	end
	local raw = pylib.read(args.reference)
	local accepted = pylib.loads(raw)
	local receipt = read((string.gsub(args.reference, "%.[^./]*$", "")) .. ".source.json")
	if receipt.snapshot_sha256 ~= pylib.sha256(raw) or receipt.source ~= accepted.source then
		pylib.eprint("accepted platform snapshot differs from its calibration receipt")
		return 1
	end
	local candidate = read(args.candidate .. "/baseline.json")
	local ok, outcome = pcall(function()
		local replay = nil
		if args.replay then
			grade_hosted.verify_replay_host(args.candidate, args.replay)
			replay = read(args.replay .. "/baseline.json")
		end
		return grade_hosted.decision(candidate, accepted, replay)
	end)
	if not ok then
		outcome = pylib.ordered({
			status = if args.replay then "invalid_replay" else "invalid_sample",
			replay_source = pylib.null,
			problems = pylib.array({ tostring(outcome) }),
		}, { "status", "replay_source", "problems" })
	end
	outcome.accepted_source = accepted.source
	outcome.accepted_snapshot_sha256 = receipt.snapshot_sha256
	local keys = pylib.keys(outcome)
	local first = {}
	for _, key in keys do
		if key ~= "accepted_source" and key ~= "accepted_snapshot_sha256" then
			table.insert(first, key)
		end
	end
	table.insert(first, "accepted_source")
	table.insert(first, "accepted_snapshot_sha256")
	pylib.ordered(outcome, first)
	pylib.write(args.candidate .. "/comparison.json", pylib.dumps(outcome, { indent = 2 }) .. "\n")
	if args.plan then
		local previous = if pylib.isFile(args.plan) then pylib.read(args.plan) else ""
		local source = pylib.get(outcome, "replay_source") or ""
		pylib.write(args.plan, previous .. `source={source}\n`)
		if outcome.status == "replay_required" then
			print(`Replaying {outcome.replay_source} on the candidate runner.`)
			return 0
		end
	end
	if outcome.status == "control_drift" then
		print("Inconclusive: OpenResty drifted on the same runner.")
	end
	for _, problem in outcome.problems do
		print(problem)
	end
	return if outcome.status ~= "pass" then 1 else 0
end

if pylib.isMain("grade_hosted.luau") then
	pylib.exit(main)
end

return grade_hosted

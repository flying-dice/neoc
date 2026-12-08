--!nonstrict
-- Grade a hosted neighbor check with the historical and same-runner comparisons.
--
--   scripts/lute.sh run grade_hosted.luau CANDIDATE REFERENCE --out FILE [--plan FILE | --replay FILE]

local pylib = require("../../../../neoc/benchmarks/lib/pylib")
local regression = require("./regression")

local grade_hosted = {}

grade_hosted.HOSTED_PROFILE = "github-hosted-ubuntu-24.04-x64-4cpu"

local ORDER = {
	"status", "replay_source", "same_runner", "problems", "historical", "accepted_source", "accepted_snapshot_sha256",
}

function grade_hosted.control_images(snapshot)
	local services = { openresty = true, postgres = true, redis = true }
	if snapshot.operation == "io" then
		services["io-upstream"] = true
	end
	local images = {}
	for _, line in snapshot.provenance do
		local service, hex = string.match(line, "^([%w_%-]+) sha256:(%w+)")
		-- `\b` after the 64 hex digits: the digest ends there and no word character follows
		local word = string.match(line, "^[%w_%-]+ sha256:([%w_]+)")
		if service and word and #word == 64 and string.match(word, "^[0-9a-f]+$") and services[service] then
			images[service] = "sha256:" .. word
		end
	end
	local count = 0
	for service in services do
		count += 1
		if images[service] == nil then
			error("incomplete control image provenance", 0)
		end
	end
	for _ in images do
		count -= 1
	end
	if count ~= 0 then
		error("incomplete control image provenance", 0)
	end
	return images
end

local function result(fields)
	return pylib.ordered(fields, ORDER)
end

local function with(base, overrides)
	local out = table.clone(base)
	for k, v in overrides do
		out[k] = v
	end
	return pylib.ordered(out, ORDER)
end

function grade_hosted.decision(current, accepted, replay)
	local outcome = result({
		status = "incompatible",
		replay_source = pylib.null,
		same_runner = pylib.null,
		problems = pylib.array({}),
	})
	local ok, historical = pcall(regression.compare, current, accepted)
	if not ok then
		return with(outcome, { status = "invalid_sample", problems = pylib.array({ tostring(historical) }) })
	end
	outcome.historical = historical
	if #historical.configuration > 0 then
		return with(outcome, { problems = historical.configuration })
	end
	local measured = historical
	local needs_replay = historical.cpu_model_changed or #historical.openresty_drift > 0
	if needs_replay then
		local source = pylib.get(accepted, "source") or ""
		if
			accepted.runner.profile ~= grade_hosted.HOSTED_PROFILE
			or not (#source == 40 and string.match(source, "^[0-9a-f]+$"))
		then
			return with(outcome, { problems = pylib.array({ "replay requires an immutable, accepted hosted revision" }) })
		end
		outcome.replay_source = source
		if replay == nil then
			return with(outcome, { status = "replay_required" })
		end
		local replayed, failure = pcall(function()
			if replay.source ~= source then
				error("replay source differs from the accepted revision", 0)
			end
			for _, key in { "run", "attempt", "runner_image" } do
				local value = pylib.get(current, key)
				if not value or value == "" or not pylib.equal(pylib.get(replay, key), value) then
					error(`replay differs from the candidate job in {key}`, 0)
				end
			end
			if not pylib.equal(grade_hosted.control_images(replay), grade_hosted.control_images(current)) then
				error("candidate and replay used different control images", 0)
			end
			local compared = regression.compare(current, replay)
			if #compared.configuration > 0 or compared.cpu_model_changed then
				error("replay differs from the candidate workload or runner", 0)
			end
			return compared
		end)
		if not replayed then
			return with(outcome, { status = "invalid_replay", problems = pylib.array({ tostring(failure) }) })
		end
		measured = failure
		outcome.same_runner = measured
	elseif replay ~= nil then
		return with(outcome, { status = "invalid_replay", problems = pylib.array({ "the historical control is comparable" }) })
	end
	if #measured.openresty_drift > 0 then
		return with(outcome, { status = "control_drift", problems = measured.openresty_drift })
	end
	if #measured.neocloud_regressions > 0 then
		return with(outcome, { status = "regression", problems = measured.neocloud_regressions })
	end
	return with(outcome, { status = "pass" })
end

function grade_hosted.main(argv: { string }): number
	local args = pylib.parseArgs(argv, {
		{ name = "candidate" },
		{ name = "reference" },
		{ name = "--plan" },
		{ name = "--replay" },
		{ name = "--out", required = true },
	})
	if args.plan and args.replay then
		error({ usage = "plan before collecting the replay" })
	end
	local raw = pylib.read(args.reference)
	local accepted = pylib.loads(raw)
	local receipt = pylib.readJson((string.gsub(args.reference, "%.[^./]*$", "")) .. ".source.json")
	if
		receipt.snapshot_sha256 ~= pylib.sha256(raw)
		or receipt.source ~= accepted.source
		or accepted.mode ~= "calibrate"
		or not accepted.gate.passed
	then
		error({ systemExit = "accepted snapshot differs from its calibration receipt" }, 0)
	end
	local current = pylib.readJson(args.candidate)
	local replay = if args.replay then pylib.readJson(args.replay) else nil
	local outcome = grade_hosted.decision(current, accepted, replay)
	outcome.accepted_source = accepted.source
	outcome.accepted_snapshot_sha256 = receipt.snapshot_sha256
	pylib.write(args.out, pylib.dumps(outcome, { indent = 2 }) .. "\n")
	if args.plan then
		local existing = if pylib.exists(args.plan) then pylib.read(args.plan) else ""
		local source = outcome.replay_source
		pylib.write(args.plan, existing .. `source={if pylib.isNull(source) then "" else source}\n`)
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
	pylib.exit(grade_hosted.main)
end

return grade_hosted

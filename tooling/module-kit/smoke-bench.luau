--!nonstrict
-- smoke.sh's check of a bench against Lute's own library: both sides timed `encode_ints` and agree on its result.
-- It asserts what must hold on any machine and no ratio (a ratio is timing).
--
--   lute run smoke-bench.luau PATH/TO/bench.json

local fs = require("@std/fs")
local process = require("@lute/process")

local json = require("./lib/json")

local function check(condition, message: string)
	if not condition then
		print("smoke-bench: " .. message)
		process.exit(1)
	end
end

local function allPositive(times): boolean
	if type(times) ~= "table" or #times == 0 then
		return false
	end
	for _, time in times do
		if not (type(time) == "number" and time > 0) then
			return false
		end
	end
	return true
end

local report = json.loads(fs.readFileToString(process.args[2]))
check(report.environment.lute == "1.0.0", "environment.lute is " .. tostring(report.environment.lute))
check(next(report.not_measured) == nil, "a reference was not measured")
local operation = report.operations.encode_ints
check(operation ~= nil, "no encode_ints operation")
local entry = operation["lute-std-json"]
check(entry ~= nil and entry.measured == true and entry.provided == true and entry.error == nil, "lute-std-json did not time encode_ints")
check(allPositive(operation.neoc.times), "neoc timed nothing")
check(allPositive(entry.times), "lute-std-json timed nothing")
check(entry.same_result == true, "the two sides disagree: " .. tostring(entry.their_check))

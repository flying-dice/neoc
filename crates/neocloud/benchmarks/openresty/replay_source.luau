--!nonstrict
-- performance.yml's replay step: print the accepted revision to replay when the historical verdict asks for one.
--
--   scripts/lute.sh run crates/neocloud/benchmarks/openresty/replay_source.luau VERDICT.json

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local function main(argv: { string }): number
	local verdict = pylib.readJson(argv[1])
	if verdict.status == "replay-required" then
		local revision = verdict.reference_source
		if type(revision) ~= "string" or not string.match(revision, "^%x+$") or #revision ~= 40 or string.match(revision, "%u") then
			error({ systemExit = "The hosted baseline has no valid source revision for replay" }, 0)
		end
		print(revision)
	end
	return 0
end

if pylib.isMain("replay_source.luau") then
	pylib.exit(main)
end

return { main = main }

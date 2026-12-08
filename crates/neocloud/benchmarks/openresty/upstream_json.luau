--!nonstrict
-- The upstream JSON document the four-app benchmark serves (run.sh writes it to $BENCH_FIXTURES/upstream.json):
--
--   scripts/lute.sh run crates/neocloud/benchmarks/openresty/upstream_json.luau OUTPUT

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local function main(argv: { string }): number
	local records = pylib.array()
	for i = 0, 4095 do
		table.insert(
			records,
			pylib.ordered({
				id = i,
				active = i % 4 ~= 0,
				name = string.format("customer-%05d", i),
				scores = pylib.array({ i % 100, i % 17, i % 13 }),
				attributes = pylib.ordered({ region = "eu-west", note = "synthetic customer analytics record" }, { "region", "note" }),
			}, { "id", "active", "name", "scores", "attributes" })
		)
	end
	local document = pylib.ordered({ id = "bench-42", records = records, state = "ready" }, { "id", "records", "state" })
	pylib.write(argv[1], pylib.dumps(document, { compact = true }))
	return 0
end

if pylib.isMain("upstream_json.luau") then
	pylib.exit(main)
end

return { main = main }

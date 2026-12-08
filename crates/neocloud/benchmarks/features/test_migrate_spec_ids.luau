--!nonstrict
-- scripts/lute.sh run crates/neocloud/benchmarks/features/test_migrate_spec_ids.luau
local pylib = require("../../../neoc/benchmarks/lib/pylib")
local t = require("../../../neoc/benchmarks/lib/unittest")
local migrate = require("./migrate_spec_ids")

local OLD = "neoc/test_001_x.py::test_a_thing"
local NEW = 'neoc/test_001_x::a thing "quoted" caf\u{e9}'
local forward = { [OLD] = NEW }
local reverse = { [NEW] = OLD }

local function is_old(id)
	return string.find(id, ".py::", 1, true) ~= nil
end

local function is_new(id)
	return string.find(id, "::", 1, true) ~= nil and not is_old(id)
end

t.test("only quoted ids in the map are renamed, byte for byte", function()
	local text = '{\n  "tests": {\n    "' .. OLD .. '": 1,\n    "other/test.py::keep": 2,\n    "free text": "' .. OLD .. '"\n  }\n}\n'
	local renamed, count = migrate.rename(text, forward, is_old)
	t.assertEqual(count, 2)
	local back, back_count = migrate.rename(renamed, reverse, is_new)
	t.assertEqual(back_count, 2)
	t.assertEqual(back, text)
	t.assertTrue(string.find(renamed, "other/test.py::keep", 1, true))
end)

t.test("the renamed id is valid JSON text", function()
	local renamed = migrate.rename('["' .. OLD .. '"]', forward, is_old)
	t.assertEqual(pylib.loads(renamed)[1], NEW)
end)

t.test("every pytest id of the map is one-to-one", function()
	local map = pylib.readJson(pylib.parent(pylib.dirname(pylib.resolve((debug.info(1, "s")))), 4) .. "/spec/pytest-ids.json")
	local seen, count = {}, 0
	for old, new in map do
		t.assertTrue(is_old(old), old)
		t.assertFalse(seen[new], new)
		seen[new] = true
		count += 1
	end
	t.assertEqual(count, 675)
end)

t.run()

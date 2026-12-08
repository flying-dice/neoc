--!nonstrict
-- Checks of the harness's own logic (no runtimes needed): scripts/lute.sh run crates/neoc/benchmarks/lute/test_paired.luau
local pylib = require("../lib/pylib")
local t = require("../lib/unittest")
local fixtures = require("./fixtures")
local investigate = require("./investigate")
local paired = require("./paired")

local function ids(list)
	local out = {}
	for _, w in list do
		table.insert(out, w.id)
	end
	return out
end

t.test("rounds alternate which runtime goes first", function()
	local firsts = {}
	for i = 0, 3 do
		table.insert(firsts, paired.order_for(i)[1])
	end
	t.assertEqual(firsts, { "neoc", "lute", "neoc", "lute" })
end)

t.test("workload order rotates each round", function()
	t.assertEqual(paired.rotated({ 1, 2, 3 }, 0), { 1, 2, 3 })
	t.assertEqual(paired.rotated({ 1, 2, 3 }, 1), { 2, 3, 1 })
	t.assertEqual(paired.rotated({ 1, 2, 3 }, 3), { 1, 2, 3 })
	t.assertEqual(#paired.rotated({}, 2), 0)
end)

t.test("the ratio is the median of the paired ratios", function()
	local summary = paired.summarise({ neoc = { 10, 30, 12 }, lute = { 10, 10, 10 } })
	local ratios = {}
	for _, r in summary.pair_ratios do
		table.insert(ratios, r.value)
	end
	t.assertEqual(ratios, { 1.0, 3.0, 1.2 })
	t.assertAlmostEqual(summary.ratio, 1.2)
	t.assertEqual(summary.verdict, "warn")
	t.assertEqual(summary.neoc_median_ns, 12)
end)

t.test("the gate is the kits", function()
	t.assertEqual(paired.summarise({ neoc = { 11 }, lute = { 10 } }).verdict, "pass")
	t.assertEqual(paired.summarise({ neoc = { 16 }, lute = { 10 } }).verdict, "fail")
	t.assertTrue(paired.summarise({ neoc = { 9 }, lute = { 10 } }).within_15_percent)
	t.assertFalse(paired.summarise({ neoc = { 8 }, lute = { 10 } }).within_15_percent)
end)

t.test("json output is compared as a value with its number literals", function()
	t.assertTrue(paired.same_output('{"a": 1, "b": [2.5]}', '{ "b": [2.5], "a": 1 }', "json"))
	t.assertFalse(paired.same_output('{"a": 1}', '{"a": 1.0}', "json"))
	t.assertFalse(paired.same_output('{"a": 1}', "not json", "json"))
	t.assertFalse(paired.same_output('{"a":1}', '{"a": 1}', "bytes"))
end)

t.test("a json number is not the string of its digits", function()
	t.assertFalse(paired.same_output('{"id":42}', '{"id":"42"}', "json"))
	t.assertFalse(paired.same_output("[1.5]", '["1.5"]', "json"))
	t.assertTrue(paired.same_output('{"id":42,"n":"42"}', '{"n":"42","id":42}', "json"))
end)

t.test("an unknown case is refused before anything runs", function()
	pylib.withTempDir(function(out)
		local report = out .. "/report.json"
		local refused = t.assertRaises(function()
			paired.main({ "run", "--neoc", "/no/neoc", "--lute", "/no/lute", "--out", report, "--case", "json-deserialize-4k", "--case", "no-such-case" })
		end)
		t.assertNotEqual(refused.systemExit, 0)
		t.assertTrue(string.find(tostring(refused.systemExit), "no-such-case", 1, true))
		t.assertFalse(pylib.exists(report))
	end)
end)

t.test("known cases are selected in manifest order", function()
	local manifest = { workloads = { { id = "a" }, { id = "b" }, { id = "c" } } }
	t.assertEqual(ids(paired.select(manifest, { "c", "a" })), { "a", "c" })
	t.assertEqual(ids(paired.select(manifest, nil)), { "a", "b", "c" })
end)

t.test("the driver line is parsed and its absence is an error", function()
	local elapsed, iters = paired.parse_elapsed("noise\nELAPSED_NS 1500 ITERS 3\n")
	t.assertEqual({ elapsed, iters }, { 1500, 3 })
	local err = t.assertRaises(function()
		paired.parse_elapsed("nothing here")
	end)
	t.assertTrue(err.WorkloadError)
end)

t.test("each runtime runs the same script and arguments", function()
	local workload = { kind = "warm", script = "w.luau", iters = 5, warm = 1, args = { doc = "d.json" } }
	local args = paired.script_args(workload, "time")
	t.assertEqual(args, { "mode=time", "iters=5", "warm=1", "doc=d.json" })
	local neoc = paired.command("neoc", "neoc", "w.luau", args)
	t.assertEqual({ table.unpack(neoc, #neoc - 3) }, args)
	t.assertEqual(paired.command("lute", "lute", "w.luau", args), { "lute", "run", "w.luau", table.unpack(args) })
	local check = paired.script_args(workload, "check")
	t.assertEqual({ check[1], check[2], check[3] }, { "mode=check", "iters=1", "warm=0" })
	t.assertEqual(#paired.script_args({ kind = "process" }, "time"), 0)
end)

t.test("the manifest names a script for every measured workload", function()
	local manifest = paired.load_manifest()
	local seen = {}
	for _, w in manifest.workloads do
		t.assertFalse(seen[w.id])
		seen[w.id] = true
		if w.kind ~= "placeholder" then
			t.assertTrue(pylib.exists(paired.HERE .. "/workloads/" .. w.script), pylib.dumps(w))
		end
	end
end)

local function size(path: string): number
	return #pylib.read(path)
end

t.test("fixtures are deterministic and sized", function()
	pylib.withTempDir(function(one)
		pylib.withTempDir(function(two)
			t.assertEqual(fixtures.write(one), fixtures.write(two))
			local small = size(one .. "/doc-4k.json")
			local large = size(one .. "/doc-512k.json")
			t.assertTrue(4096 <= small and small < 4096 + 2048, tostring(small))
			t.assertTrue(524288 <= large and large < 524288 + 2048, tostring(large))
			pylib.loads(pylib.read(one .. "/doc-4k.json"))
			local modules = 0
			for _, name in pylib.keys(fixtures.write(one)) do
				if pylib.startsWith(name, "tree/") and name ~= "tree/root.luau" then
					modules += 1
				end
			end
			t.assertEqual(modules, 50)
		end)
	end)
end)

t.test("a runtime name used twice is refused before anything runs", function()
	pylib.withTempDir(function(out)
		local report = out .. "/report.json"
		local refused = t.assertRaises(function()
			investigate.main({ "--runtime", "lute=lute:/no/a", "--runtime", "lute=lute:/no/b", "--out", report })
		end)
		t.assertTrue(string.find(tostring(refused.systemExit), "lute", 1, true))
		t.assertFalse(pylib.exists(report))
	end)
	investigate.reject_duplicates({ investigate.parse_runtime("a=lute:/x"), investigate.parse_runtime("b=lute:/x") })
end)

t.test("a relative runtime path is made absolute once and a bare name is left for the path", function()
	local explicit = investigate.parse_runtime("lute=lute:./build/release/lute")
	t.assertEqual(explicit.path, pylib.resolve("./build/release/lute"))
	t.assertEqual(string.sub(explicit.path, 1, 1), "/")
	t.assertEqual(investigate.parse_runtime("lute=lute:lute").path, "lute")
	t.assertEqual(investigate.parse_runtime("n=neoc:/opt/neoc").path, "/opt/neoc")
end)

t.test("a check's large output is captured whole", function()
	local code, out = paired.execute({ "sh", "-c", "yes a | head -c 600000" }, nil, nil, true)
	t.assertEqual(code, 0)
	t.assertEqual(#out, 600000)
end)

t.run()

--!nonstrict
-- Regression checks for feature receipts and the baseline gate.
-- scripts/lute.sh run crates/neocloud/benchmarks/features/test_bench.luau
local process_lib = require("@lute/process")
local pylib = require("../../../neoc/benchmarks/lib/pylib")
local t = require("../../../neoc/benchmarks/lib/unittest")
local bench = require("./bench")

local aggregate, gherkin_items, grade = bench.aggregate, bench.gherkin_items, bench.grade
local GHERKIN = bench.GHERKIN

local node = "neoc/test_example.py::test_example"
local call = { criteria = { { "neoc", "001", 1 } }, outcome = "PASSED", call_ns = 100 }
local configuration = { runner = "test" }

local function with(base, overrides)
	local copy = table.clone(base)
	for k, v in overrides do
		copy[k] = v
	end
	return copy
end

local function times3(run)
	return { run, run, run }
end

local function report(c)
	return aggregate(times3({ [node] = c or call }), configuration)
end

-- BaselineTests

t.test("coverage rejects altered raw evidence", function()
	pylib.withTempDir(function(root)
		pylib.write(root .. "/neoc.json", "snapshot")
		pylib.write(root .. "/neoc.raw.json.gz", "substituted")
		pylib.write(
			root .. "/neoc.source.json",
			pylib.dumps({ snapshot_sha256 = pylib.sha256("snapshot"), raw_sha256 = pylib.sha256("original trials") })
		)
		t.assertRaises(function()
			bench.verify_evidence(root)
		end, "neoc.raw.json.gz")
	end)
end)

t.test("gate compares the workloads both runs have and names the rest", function()
	local second = "neoc/test_example.py::test_second"
	local before = aggregate(times3({ [node] = call, [second] = call }), configuration)
	local slow = with(call, { call_ns = 10000000 })
	-- unchanged workload regressed, `second` was deleted, `fresh` is new
	local after = aggregate(times3({ [node] = slow, ["neoc/test_example.py::fresh"] = call }), configuration)
	t.assertEqual(#grade(before, after, 0.15, 5), 1)
	local added, removed = bench.workload_changes(before, after)
	t.assertEqual(added, { "neoc/test_example.py::fresh" })
	t.assertEqual(removed, { second })
	local unchanged = aggregate(times3({ [node] = call, ["neoc/test_example.py::fresh"] = call }), configuration)
	t.assertEqual(#grade(before, unchanged, 0.15, 5), 0)
end)

t.test("gate with no workload in common reports every change", function()
	local before = report()
	local after = aggregate(times3({ ["different::test"] = call }), configuration)
	local problems = grade(before, after, 0.15, 5)
	t.assertEqual(#problems, 1)
	t.assertIn("not comparable", problems[1]) -- no comparison happened, so the gate must not pass
	local added, removed = bench.workload_changes(before, after)
	t.assertEqual(added, { "different::test" })
	t.assertEqual(removed, { node })
end)

t.test("gate still rejects a changed mapping of a shared workload", function()
	local new_call = with(call, { criteria = { { "neoc", "001", 2 } } })
	t.assertEqual(grade(report(), report(new_call), 0.15, 5), { `{node}: requirement mapping changed` })
end)

t.test("gate detects a skipped test even if the criterion still passes", function()
	local second = "neoc/test_example.py::test_second"
	local before = aggregate(times3({ [node] = call, [second] = call }), configuration)
	local skipped = with(call, { outcome = "SKIPPED", call_ns = pylib.null })
	local after = aggregate(times3({ [node] = skipped, [second] = call }), configuration)
	t.assertIn(`{node}: PASSED became SKIPPED`, grade(before, after, 0.15, 5))
end)

t.test("gate applies tolerance and noise floor to call median", function()
	local before = report()
	local after = report(with(call, { call_ns = 119 }))
	t.assertEqual(#grade(before, after, 0.15, 5), 0)
	after = report(with(call, { call_ns = 121 }))
	t.assertEqual(#grade(before, after, 0.15, 5), 1)
end)

t.test("missing call receipt fails even when setup passes", function()
	local selection = { items = { { nodeid = node, criteria = call.criteria } } }
	pylib.withTempDir(function(path)
		local rows = {}
		for _, phase in { "setup", "teardown" } do
			table.insert(rows, pylib.dumps({ nodeid = node, phase = phase, outcome = "PASSED", duration_ns = 100 }, { sortKeys = false }))
		end
		pylib.write(path .. "/receipts.jsonl", table.concat(rows, "\n"))
		t.assertRaises(function()
			bench.summarize(selection, path)
		end, "Incomplete execution phases")
	end)
end)

t.test("process does not store the github token in its log", function()
	pylib.withTempDir(function(folder)
		local token = "synthetic-github-token"
		local env = table.clone(process_lib.env)
		env.GITHUB_TOKEN = token
		local log = folder .. "/stdout.log"
		local command = { "sh", "-c", 'echo "Bearer $GITHUB_TOKEN"' }
		t.assertEqual(bench.process(command, folder, env, log, false), 0)
		t.assertEqual(pylib.read(log), "Bearer [redacted]\n")
	end)
end)

-- GherkinTests

t.test("console scenarios name the criteria they check", function()
	local items = gherkin_items("neocloud", GHERKIN.neocloud)
	t.assertTrue(#items > 0)
	local criteria, ids = {}, {}
	local count = 0
	for _, item in items do
		for _, ref in item.criteria do
			criteria[ref] = true
		end
		ids[item.nodeid] = true
		count += 1
	end
	t.assertTrue(criteria["neocloud/037/4"])
	t.assertTrue(criteria["neocloud/022/4"]) -- a scenario may also cover another story's criterion
	local unique = 0
	for _ in ids do
		unique += 1
	end
	t.assertEqual(unique, count)
end)

t.test("neoc scenarios name the criteria they check", function()
	local items = gherkin_items("neoc", GHERKIN.neoc)
	local criteria, ids = {}, {}
	local count = 0
	for _, item in items do
		for _, ref in item.criteria do
			criteria[ref] = true
		end
		ids[item.nodeid] = true
		count += 1
	end
	for _, ref in { "neoc/001/1", "neoc/008/10", "neoc/021/5" } do
		t.assertTrue(criteria[ref], ref)
	end
	local unique = 0
	for _ in ids do
		unique += 1
	end
	t.assertEqual(unique, count)
end)

-- PlatformRatioTests

local function run_case(case, report_value)
	return pylib.withTempDir(function(out)
		if report_value ~= nil then
			pylib.mkdirs(out .. "/samples")
			pylib.write(out .. "/samples/baseline.json", pylib.dumps(report_value))
		end
		return { bench.graded_platform(out, case), pylib.exists(out .. "/ratio.json") }
	end)
end

local function rounds(neocloud, openresty, metric)
	local function three(value)
		local row = { [metric] = value }
		return { row, row, row }
	end
	return { neocloud = three(neocloud), openresty = three(openresty) }
end

t.test("cron whose only metric has no reference does not fail", function()
	local rep = { cases = { cron = rounds(5, 1, "dispatch_and_commit_ns") } }
	t.assertEqual(run_case("platform-cron", rep), { 0, true })
end)

t.test("a gated comparison over the limit fails and within it passes", function()
	local row = { put_ns = 170, get_ns = 100 }
	local base = { put_ns = 100, get_ns = 100 }
	local slow = { cases = { kv = { neocloud = { row, row, row }, openresty = { base, base, base } } } }
	local fast = { cases = { kv = { neocloud = { base, base, base }, openresty = { base, base, base } } } }
	t.assertEqual(run_case("platform-kv", slow)[1], 1)
	t.assertEqual(run_case("platform-kv", fast)[1], 0)
end)

t.test("a gated comparison that wrote no report fails", function()
	t.assertEqual(run_case("platform-kv"), { 1, false })
end)

t.test("an ungated comparison without a report is not graded", function()
	t.assertEqual(run_case("platform-cron"), { 0, false })
end)

t.run()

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

t.test("story criteria keep numbered and bulleted items through the end of the section", function()
	local criteria = require("../../../../spec/harness/criteria")
	local result = criteria("## Acceptance criteria\n\n1. First\n   continuation\n2. Second\n## Notes\n- ignored")
	t.assertEqual(result, { "First continuation", "Second" })
	t.assertEqual(criteria("## Acceptance criteria\n- First\n- Last"), { "First", "Last" })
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
	local qualification = "crates/neoc/tests/qualification/040-install-filesystem-faults.feature::"
	local hasFilesystemQualification = false
	local count = 0
	for _, item in items do
		for _, ref in item.criteria do
			criteria[ref] = true
			if ref == "neoc/040/3" and pylib.startsWith(item.nodeid, qualification) then
				hasFilesystemQualification = true
			end
		end
		ids[item.nodeid] = true
		count += 1
	end
	t.assertTrue(hasFilesystemQualification, "Linux package recovery scenarios must appear in the acceptance inventory")
	for _, ref in { "neoc/001/1", "neoc/008/10", "neoc/021/5", "neoc/044/2" } do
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

t.test("the neocloud-ui lane builds a pytest command from its paths, and a Luau lane refuses to", function()
	local command = bench.pytest_command("neocloud-ui", { "-k", "x" }, false)
	t.assertEqual(table.concat(command, " "), "python3 -B -m pytest -p feature_receipts -p no:cacheprovider -q neocloud/ui -k x")
	t.assertRaises(function()
		bench.pytest_command("neoc", {}, false)
	end, "Luau spec runner")
end)

t.test("only the allowed runner options are forwarded, and --receipts and --ids-file are the benchmark's", function()
	local options, filters = bench.runner_options({ "--target", "docker", "--image-tag=edge", "some text" })
	t.assertEqual(options, { { "--target", "docker" }, { "--image-tag", "edge" } })
	t.assertEqual(filters, { "some text" })
	for _, reserved in { "--receipts", "--ids-file", "--id", "--file", "--list", "--spec-report", "--bogus" } do
		t.assertRaises(function()
			bench.runner_options({ reserved, "x" })
		end, "not a spec runner option", reserved)
	end
end)

t.test("a requested test with no receipt fails the round", function()
	pylib.withTempDir(function(out)
		pylib.write(out .. "/receipts.json", pylib.dumps({ suite = "neoc", target = "local", exit = 0, complete = true, tests = { { id = "neoc/a::one", outcome = "passed", seconds = 0.5 } } }))
		local selection = {
			target = "local",
			items = {
				{ nodeid = "neoc/a::one", criteria = pylib.array() },
				{ nodeid = "neoc/a::two", criteria = pylib.array() },
			},
		}
		t.assertRaises(function()
			bench.summarize_spec(selection, out)
		end, "Feature receipts")
	end)
end)

t.test("a selection that matches no test is refused before the runner starts", function()
	pylib.withTempDir(function(out)
		t.assertRaises(function()
			bench.spec_run(out, "neoc", { "no test has this text in its name 8f3a" })
		end, "No feature tests selected")
		t.assertFalse(pylib.exists(out .. "/ids.txt"))
	end)
end)

t.test("the cold-install test runs first, in an invocation of its own", function()
	for _, entry in bench.LANES do
		if entry[1] == "neocloud-embedded" then
			t.assertEqual(entry[2].first, "neocloud/test_001_one_node::first start downloads the database server once")
			local listed = false
			for _, id in entry[2].entries do
				listed = listed or id == entry[2].first
			end
			t.assertTrue(listed)
		end
	end
end)

t.test("a reference from before the Luau spec port is not graded against Luau receipts", function()
	pylib.withTempDir(function(directory)
		local path = directory .. "/neoc.json"
		pylib.write(path, "{}")
		t.assertTrue(bench.predates_spec_port("neoc", path, { tests = { ["neoc/test_001_x.py::test_a"] = {} } }))
		t.assertFalse(bench.predates_spec_port("neoc", path, { tests = { ["neoc/test_001_x::a"] = {} } }))
		pylib.write(directory .. "/neoc.source.json", pylib.dumps({ id_migration = { id_map = "spec/pytest-ids.json" } }))
		t.assertTrue(bench.predates_spec_port("neoc", path, { tests = { ["neoc/test_001_x::a"] = {} } }))
		-- the pytest lane's references are still comparable with a pytest run
		t.assertFalse(bench.predates_spec_port("neocloud-ui", path, { tests = { ["neocloud/ui/test_x.py::test_a"] = {} } }))
	end)
end)

t.run()

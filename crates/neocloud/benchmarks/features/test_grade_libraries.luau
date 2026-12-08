--!nonstrict
-- scripts/lute.sh run crates/neocloud/benchmarks/features/test_grade_libraries.luau
local pylib = require("../../../neoc/benchmarks/lib/pylib")
local t = require("../../../neoc/benchmarks/lib/unittest")
local grade_libraries = require("./grade_libraries")

local source_for_replay = grade_libraries.source_for_replay

local function reference()
	local function workload()
		return { example = { fixture = "same-input" } }
	end
	local function profile()
		return { profile = "github-hosted-ubuntu-24.04-x64", cpu_model = "cpu-A", cpuset = "0,1" }
	end
	return {
		modules = {
			source = string.rep("a", 40),
			control = { recipe = "stable" },
			schema = 1,
			rounds = 7,
			topology_profile = { backends = "same" },
			cases = workload(),
			runner = profile(),
		},
		cli = { source = string.rep("a", 40), cases = workload(), environment = profile() },
	}
end

local function setup()
	local old = reference()
	local new = pylib.deepcopy(old)
	new.modules.source = string.rep("b", 40)
	return old, new, { cli = {}, modules = {} }
end

t.test("changed cpu replays accepted commit", function()
	local old, new, problems = setup()
	new.modules.runner.cpu_model = "cpu-B"
	t.assertEqual(source_for_replay(new, old, problems), string.rep("a", 40))
end)

t.test("control drift can replay but candidate only regression fails directly", function()
	local old, new, problems = setup()
	problems.modules = { "a: neoc_ns_per_call increased 80%" }
	t.assertEqual(source_for_replay(new, old, problems), nil)
	table.insert(problems.modules, "b: OpenResty control moved +30%")
	t.assertEqual(source_for_replay(new, old, problems), string.rep("a", 40))
end)

t.test("an incompatible fixture or allocation needs a new calibration", function()
	local old, new, problems = setup()
	new.modules.runner.cpu_model = "cpu-B"
	new.modules.runner.cpuset = "2,3"
	t.assertEqual(source_for_replay(new, old, problems), nil)
	new.modules.runner.cpuset = "0,1"
	new.modules.cases.example.fixture = "new-fixture"
	t.assertEqual(source_for_replay(new, old, problems), nil)
end)

t.test("a pre-port reference's environment.python does not stop a replay", function()
	local old, new, problems = setup()
	old.cli.environment.python = "3.12.1"
	new.modules.runner.cpu_model = "cpu-B"
	t.assertEqual(source_for_replay(new, old, problems), string.rep("a", 40))
	new.cli.environment.cpuset = "2,3"
	t.assertEqual(source_for_replay(new, old, problems), nil)
end)

t.run()

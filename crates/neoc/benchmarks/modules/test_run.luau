--!nonstrict
-- scripts/lute.sh run crates/neoc/benchmarks/modules/test_run.luau
local pylib = require("../lib/pylib")
local t = require("../lib/unittest")
local run = require("./run")

local HERE = run.HERE

local function startsWith(s, p)
	return pylib.startsWith(s, p)
end

t.test("regular fixtures keep their original driver bytes", function()
	local measure = pylib.read(HERE .. "/measure.luau")
	pylib.withTempDir(function(folder)
		for _, name in pylib.glob(HERE .. "/cases", "*.luau") do
			local source = pylib.read(HERE .. "/cases/" .. name)
			if not startsWith(source, "-- benchmark-cleanup\n") then
				local stem = pylib.stem(name)
				local module = "@neoc/" .. string.sub(stem, string.find(stem, "-", 1, true) + 1)
				local driver = pylib.read(run.write_driver(folder, module))
				t.assertEqual(driver, "local function make_cases()\n" .. source .. "\nend\n" .. measure, module)
			end
		end
	end)
end)

t.test("registrations are the modules the paired matrix accounts for", function()
	local manifest = pylib.readJson(pylib.parent(HERE, 1) .. "/openresty/module_cases.json")
	local accounted = {}
	for _, row in manifest.cases do
		accounted[row.module] = true
	end
	for _, row in manifest.gaps do
		accounted[row.module] = true
	end
	local found = run.registrations()
	local count = 0
	for _ in found do
		count += 1
	end
	t.assertEqual(count, 44)
	t.assertEqual(found, accounted)
end)

t.test("a module measured under its former name counts as measured", function()
	local rows = {}
	local listing = {}
	run.inventory(false, function(line)
		table.insert(listing, line)
		local name, status = table.unpack(pylib.split(line, "\t"))
		rows[name] = status
	end)
	t.assertEqual(rows["@neoc/json"], "measured")
	t.assertEqual(rows["@neoc/fs"], "measured")
	for name in rows do
		t.assertTrue(startsWith(name, "@neoc/"), name)
	end
end)

local function benchmark_process(diagnostic: string, exit_code: number?)
	local stderr = {}
	local saved_command, saved_write = run.command, run.write_stderr
	run.command = function()
		return { "sh", "-c", 'echo 12345; printf "%s" "$1" >&2; exit ' .. tostring(exit_code or 0), "sh", diagnostic }
	end
	run.write_stderr = function(text)
		table.insert(stderr, text)
	end
	local ok, result = pcall(function()
		return pylib.withTempDir(function(folder)
			return run.trial("neoc", folder .. "/driver.luau", "@neoc/example", 1, 1, {})
		end)
	end)
	run.command, run.write_stderr = saved_command, saved_write
	return ok, result, table.concat(stderr)
end

t.test("success with a rust panic is rejected", function()
	for _, thread in { "'worker'", "'tokio-rt-worker' (42)" } do
		local panic = `\nthread {thread} panicked at src/main.rs:2:3:\nworker failed\n`
		local ok, err, stderr = benchmark_process(panic)
		t.assertFalse(ok)
		t.assertTrue(string.find(tostring(err), "Rust panic", 1, true))
		t.assertEqual(stderr, panic)
	end
end)

t.test("normal diagnostic is forwarded without rejecting timing", function()
	local diagnostic = "warning: using a fallback\n"
	local ok, result, stderr = benchmark_process(diagnostic)
	t.assertTrue(ok)
	t.assertEqual(result, "12345")
	t.assertEqual(stderr, diagnostic)
end)

t.test("nonzero exit retains status and diagnostics", function()
	local diagnostic = "could not finish\n"
	local ok, err, stderr = benchmark_process(diagnostic, 7)
	t.assertFalse(ok)
	t.assertEqual(err.returncode, 7)
	t.assertEqual(err.stdout, "12345\n")
	t.assertEqual(err.stderr, diagnostic)
	t.assertEqual(stderr, diagnostic)
end)

t.test("requires magnitude repeatability and a healthy guard", function()
	local function score(gain, wins, guard)
		return run.decision(pylib.ordered({ target = { gain_pct = gain, faster_pairs = wins }, guard = { gain_pct = guard } }, { "target", "guard" }), false)
	end
	t.assertEqual(score(5, 6, -5), "keep")
	t.assertEqual(score(4.999, 7, 0), "review")
	t.assertEqual(score(20, 5, 0), "review")
	t.assertEqual(score(60, 7, -5.001), "review")
end)

t.test("exact five percent guard from integer clocks is accepted", function()
	t.assertEqual(run.gain_pct({ baseline = 100, candidate = 105 }), -5)
	t.assertEqual(run.gain_pct({ baseline = 100, candidate = 95 }), 5)
end)

t.test("resource bound applies during calibration as well as scoring", function()
	local counts = {}
	local function sample(count)
		table.insert(counts, count)
		return count
	end
	t.assertEqual(run.calibrate(sample, 20), 20)
	t.assertEqual(counts, { 1, 8, 20 })
end)

t.test("slow operations can use longer samples on both builds", function()
	t.assertEqual(
		run.calibrate(function(count)
			return count * 400000000
		end, 8, 2000000000),
		5
	)
end)

t.test("control checks both directions and every case", function()
	for _, gain in { -6, 6 } do
		t.assertEqual(run.decision(pylib.ordered({ a = { gain_pct = 0 }, b = { gain_pct = gain } }, { "a", "b" }), true), "noisy")
	end
end)

t.test("replay archived decisions from raw timings", function()
	for _, dir in pylib.listdir(HERE .. "/results") do
		local folder = HERE .. "/results/" .. dir
		if pylib.isDir(folder) then
			for _, file in pylib.glob(folder, "*.json") do
				local report = pylib.readJson(folder .. "/" .. file)
				-- The Python test raised KeyError on the archived io-compile files, which are not module reports; a file
				-- without `modules` is skipped here.
				for _, module in pylib.keys(report.modules or {}) do
					local row = report.modules[module]
					local scores = {}
					for _, name in pylib.keys(row.cases) do
						local case = row.cases[name]
						local gains = {}
						for _, sample in case.pairs_ns do
							table.insert(gains, run.gain_pct(sample))
						end
						t.assertEqual(#gains, report.rounds)
						local wins = 0
						for _, g in gains do
							if g > 0 then
								wins += 1
							end
						end
						scores[name] = { gain_pct = pylib.median(gains), faster_pairs = wins }
					end
					scores = pylib.ordered(scores, pylib.keys(row.cases))
					t.assertEqual(run.decision(scores, report.control), row.decision, folder .. "/" .. file .. " " .. module)
				end
			end
		end
	end
end)

t.test("a control written with the default arguments is accepted by the candidate run", function()
	local host = run.host_info()
	local builds = pylib.ordered({ baseline = { sha256 = "abc" }, candidate = { sha256 = "def" } }, { "baseline", "candidate" })
	local report = pylib.ordered({
		host = host,
		control = true,
		builds = builds,
		target_sample_ms = run.TARGET_NS // 1000000,
		grants = pylib.array({}),
		rounds = run.ROUNDS,
		max_iterations = run.MAX_ITERATIONS,
	}, { "host", "control", "builds", "target_sample_ms", "grants", "rounds", "max_iterations" })
	local read_back = pylib.loads(pylib.dumps(report, { indent = 2 }))
	local defaults = { grant = {}, sample_ms = run.TARGET_NS // 1000000, max_iterations = run.MAX_ITERATIONS }
	t.assertTrue(run.control_usable(read_back, builds, run.host_info(), defaults))
	t.assertFalse(run.control_usable(read_back, builds, run.host_info(), { grant = { "@neoc/fs" }, sample_ms = defaults.sample_ms, max_iterations = defaults.max_iterations }))
end)

t.run()

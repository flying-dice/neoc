-- Acceptance check for the scoreboard (scripts/lute-tests.luau) itself, over scripts/lute-tests.fixtures:
-- it tells a passing file from a failing one, names the first failing case, accepts a file that fails only its expected
-- gap (and nothing else), ends hung runs, and refuses bad usage.
--
--   cargo build -p neoc && scripts/lute.sh run scripts/lute-tests.check.luau [--neoc path]
--
-- The scoreboard is run by the runtime that runs this check: the pinned Lute (as above), or neoc
-- (`neoc run --allow <the @lute modules> scripts/lute-tests.check.luau -- [--neoc path]`), so the same check proves the
-- scoreboard on both. `--neoc` is the neoc the scoreboard judges (its own default otherwise: target/debug/neoc).

local path = require("@std/path")
local process = require("@lute/process")

local function resolve(...: string): string
	return path.format(path.resolve(...))
end

local repo = resolve(path.dirname(process.args[1]), "..")
local fixtures = resolve(repo, "scripts/lute-tests.fixtures")
local scoreboardScript = resolve(repo, "scripts/lute-tests.luau")

-- The modules the scoreboard itself loads, granted when neoc runs it (Lute has no permission model).
local GRANTS = "@lute/fs,@lute/process,@lute/system,@lute/task"

--- The check itself, run under a guard (below).
local function main()
	local judged: { string } = {}
	local args = process.args
	if args[2] == "--neoc" and args[3] ~= nil then
		judged = { "--neoc", resolve(args[3]) }
	elseif args[2] ~= nil then
		print(`usage: scripts/lute.sh run scripts/lute-tests.check.luau [--neoc path]`)
		process.exit(2)
	end

	local runtime = process.execPath()
	local onNeoc = string.find(string.lower(path.basename(runtime) or ""), "neoc", 1, true) ~= nil

	type Run = { code: number, out: string, err: string, seconds: number }

	local function scoreboard(...: string): Run
		local argv = if onNeoc
			then { runtime, "run", "--no-prompt", "--allow", GRANTS, scoreboardScript, "--" }
			else { runtime, "run", scoreboardScript }
		for _, a in judged do
			table.insert(argv, a)
		end
		for _, a in { ... } do
			table.insert(argv, a)
		end
		local started = os.clock()
		local result = process.run(argv, { cwd = repo })
		return { code = result.exitcode, out = result.stdout, err = result.stderr, seconds = os.clock() - started }
	end

	local function has(text: string, part: string): boolean
		return string.find(text, part, 1, true) ~= nil
	end

	local failures = 0
	local function check(name: string, ok: boolean, run: Run?)
		print(`{if ok then "ok  " else "FAIL"}  {name}`)
		if not ok then
			failures += 1
			if run then
				local body = string.gsub(run.out .. run.err, "([^\n]*)\n", "      | %1\n")
				print(`      exit {run.code}\n{body}`)
			end
		end
	end

	local both = scoreboard("--root", fixtures, "std/")
	check("a passing file is PASS", has(both.out, "PASS  std/pass.test.luau\n"), both)
	check(
		"a failing file is FAIL with its first failing case and diagnostic",
		has(both.out, "FAIL  std/fail.test.luau  fixture.fails on purpose: eq: 1 ~= 2 (tests/std/fail.test.luau:11)\n"),
		both
	)
	check("the count is given and a failure exits 1", has(both.out, "Passing: 1 / 2") and both.code == 1, both)

	local pass = scoreboard("--root", fixtures, "std/pass")
	check("all passing exits 0", pass.code == 0 and has(pass.out, "Passing: 1 / 1"), pass)

	local floorMet = scoreboard("--root", fixtures, "--at-least", "1", "std/")
	check(
		"--at-least fails when a file fails though the floor is met, naming it",
		floorMet.code == 1
			and has(floorMet.out, "Passing: 1 / 2")
			and has(floorMet.out, "Regression: 1 file fails: std/fail.test.luau"),
		floorMet
	)
	local floorMissed = scoreboard("--root", fixtures, "--at-least", "2", "std/")
	check(
		"--at-least fails when fewer pass, and says so",
		floorMissed.code == 1 and has(floorMissed.out, "fewer than the floor of 2"),
		floorMissed
	)
	local floorBelow = scoreboard("--root", fixtures, "--at-least", "0", "std/pass")
	check(
		"--at-least names a floor to raise",
		floorBelow.code == 0 and has(floorBelow.out, "raise scripts/lute-tests.floor to 1"),
		floorBelow
	)
	local floorGap = scoreboard("--root", fixtures, "--at-least", "0", "batteries/gap.test")
	check(
		"--at-least passes a file that fails only its expected gap",
		floorGap.code == 0 and has(floorGap.out, "GAP   batteries/gap.test.luau"),
		floorGap
	)
	local floorGapToFail = scoreboard("--root", fixtures, "--at-least", "0", "batteries/gapmore")
	check(
		"--at-least fails when a file with an expected gap fails outside it (GAP turned FAIL)",
		floorGapToFail.code == 1 and has(floorGapToFail.out, "Regression: 1 file fails: batteries/gapmore.test.luau"),
		floorGapToFail
	)

	-- expected gaps (the root's gaps.json): a file that fails only listed cases meets the goal, any other failure does not
	local gap = scoreboard("--root", fixtures, "batteries/gap.test")
	check(
		"a file failing only its expected gap is GAP and exits 0",
		gap.code == 0
			and has(gap.out, "GAP   batteries/gap.test.luau  fails only its expected gap (fixture gap): gap.is not built\n")
			and has(gap.out, "Passing: 0 / 1")
			and has(gap.out, "Expected gaps: 1 (batteries/gap.test.luau)"),
		gap
	)
	local gapMore = scoreboard("--root", fixtures, "batteries/gapmore")
	check(
		"a file failing a case outside its gap is FAIL, naming that case, and exits 1",
		gapMore.code == 1
			and has(gapMore.out, "FAIL  batteries/gapmore.test.luau  fails outside its expected gap: gapmore.regressed\n"),
		gapMore
	)
	local gapStale = scoreboard("--root", fixtures, "batteries/gapstale")
	check(
		"a listed case that passes is reported as a stale gap",
		gapStale.code == 0
			and has(gapStale.out, "GAP   batteries/gapstale.test.luau")
			and has(
				gapStale.out,
				"stale gap: remove from scripts/lute-tests.fixtures/gaps.json, these now pass: gapstale.was built since"
			),
		gapStale
	)
	local unreported =
		scoreboard("--root", fixtures, "--neoc", resolve(fixtures, "unreported-neoc.sh"), "batteries/gap.test")
	check(
		"a file whose reporter counts more failures than it names is FAIL, not GAP, and exits 1",
		unreported.code == 1
			and has(unreported.out, "FAIL  batteries/gap.test.luau  the reporter counts 2 failed but names 1")
			and not has(unreported.out, "GAP "),
		unreported
	)
	local noGap = scoreboard("--root", fixtures, "std/fail")
	check(
		"a failing file with no gap listed stays FAIL",
		noGap.code == 1 and has(noGap.out, "FAIL  std/fail.test.luau") and not has(noGap.out, "GAP"),
		noGap
	)

	local none = scoreboard("--root", fixtures, "no-such-file")
	check("a selection matching no file exits 2 and says so", none.code == 2 and has(none.err, "matches"), none)

	local hang = scoreboard("--root", fixtures, "--timeout", "1", "hang")
	check("a file that never ends is FAIL at its timeout", hang.code == 1 and has(hang.out, "timed out after 1s"), hang)

	local stubborn =
		scoreboard("--root", fixtures, "--neoc", resolve(fixtures, "stubborn-neoc.sh"), "--timeout", "1", "hang")
	check(
		`a run that ignores SIGTERM and leaves its pipes held still ends ({string.format("%.1f", stubborn.seconds)}s)`,
		stubborn.code == 1 and has(stubborn.out, "timed out after 1s") and stubborn.seconds < 10,
		stubborn
	)

	for _, case in
		{
			{ { "--timeout" }, "--timeout needs a value" },
			{ { "--json" }, "--json needs a value" },
			{ { "--neoc" }, "--neoc needs a value" },
			{ { "--timeout", "--json", "x.json" }, "--timeout needs a value" },
			{ { "--timeout", "0" }, "positive number" },
			{ { "--timeout", "-1" }, "positive number" },
			{ { "--timeout", "Infinity" }, "positive number" },
			{ { "--timeout", "soon" }, "positive number" },
			{ { "--at-least" }, "--at-least needs a value" },
			{ { "--at-least", "two" }, "whole number" },
			{ { "--at-least", "1.5" }, "whole number" },
			{ { "--at-least", "-1" }, "whole number" },
			{ { "--bogus" }, "unknown option" },
		} :: { { any } }
	do
		local extra: { string }, why: string = case[1], case[2]
		local run = scoreboard("--root", fixtures, table.unpack(extra))
		check(
			`{table.concat(extra, " ")} is refused before any file runs`,
			run.code == 2 and has(run.err, why) and not has(run.out, "PASS") and not has(run.out, "FAIL"),
			run
		)
	end

	print(if failures > 0 then `\n{failures} check(s) failed` else "\nall checks pass")
	process.exit(if failures > 0 then 1 else 0)
end

-- Lute v1.0.0 exits 0 when the main thread raises after it has yielded (neoc exits 1), and every process call yields,
-- so an error in the check could pass: catch it and exit 1.
local ok, err = xpcall(main, debug.traceback)
if not ok then
	print(`scripts/lute-tests.check.luau failed: {err}`)
	process.exit(1)
end

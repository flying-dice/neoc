-- Acceptance check for the scoreboard (scripts/lute-tests.luau) itself, over scripts/lute-tests.fixtures:
-- it tells a passing file from a failing one, names the first failing case, accepts a file that fails only its expected
-- gap (and nothing else), ends hung runs (and sees that they are gone, or fails loudly when they cannot be ended), and
-- refuses bad usage.
--
--   cargo build -p neoc && scripts/lute.sh run scripts/lute-tests.check.luau [--neoc path] [--nonce token]
--
-- The scoreboard is run by the runtime that runs this check: the pinned Lute (as above), or neoc
-- (`neoc run --allow <the @lute modules> scripts/lute-tests.check.luau [--neoc path]`), so the same check proves the
-- scoreboard on both. `--neoc` is the neoc the scoreboard judges (its own default otherwise: target/debug/neoc).

local fs = require("@std/fs")
local json = require("@std/json")
local path = require("@std/path")
local process = require("@lute/process")
local system = require("@lute/system")

local windows = string.lower(system.os) == "windows_nt"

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
	local nonce: string? = nil
	local args = process.args
	local a = 2
	while args[a] ~= nil do
		if args[a] == "--neoc" and args[a + 1] ~= nil then
			judged = { "--neoc", resolve(args[a + 1]) }
		elseif args[a] == "--nonce" and args[a + 1] ~= nil and string.match(args[a + 1], "^[%w_-]+$") then
			nonce = args[a + 1]
		else
			print(`usage: scripts/lute.sh run scripts/lute-tests.check.luau [--neoc path] [--nonce token]`)
			process.exit(2)
		end
		a += 2
	end

	local runtime = process.execPath()
	local onNeoc = string.find(string.lower(path.basename(runtime) or ""), "neoc", 1, true) ~= nil

	type Run = { code: number, out: string, err: string, seconds: number }

	--- Runs the scoreboard with `env` added to this process's environment.
	local function scoreboardWith(env: { [string]: string }?, ...: string): Run
		local argv = if onNeoc
			then { runtime, "run", "--no-prompt", "--allow", GRANTS, scoreboardScript }
			else { runtime, "run", scoreboardScript }
		for _, a in judged do
			table.insert(argv, a)
		end
		for _, a in { ... } do
			table.insert(argv, a)
		end
		local started = os.clock()
		local result = process.run(argv, { cwd = repo, env = env })
		return { code = result.exitcode, out = result.stdout, err = result.stderr, seconds = os.clock() - started }
	end

	local function scoreboard(...: string): Run
		return scoreboardWith(nil, ...)
	end

	--- A file for the stubborn fixture to append its process id to; `takePids` reads the ids and removes the file.
	local pidFiles = 0
	local function pidFile(): string
		pidFiles += 1
		local unique = `{os.time()}-{string.match(tostring({}), "%x+$") or ""}-{pidFiles}`
		return resolve(system.tmpdir(), `lute-tests-check-{unique}.pids`)
	end
	local function takePids(file: string): { string }
		local pids = {}
		if fs.exists(file) then
			for pid in string.gmatch(fs.readFileToString(file), "%d+") do
				table.insert(pids, pid)
			end
			fs.remove(file)
		end
		return pids
	end

	--- Whether process `pid` is still running.
	local function alive(pid: string): boolean
		local argv = if windows
			then {
				"powershell",
				"-NoProfile",
				"-NonInteractive",
				"-Command",
				`if (Get-Process -Id {pid} -ErrorAction SilentlyContinue) \{ exit 0 } else \{ exit 1 }`,
			}
			else { "kill", "-0", pid }
		return process.run(argv, { stdio = "none" }).exitcode == 0
	end

	--- The ids among `pids` still running; each is then ended, so a failed check leaves nothing behind.
	local function survivors(pids: { string }): { string }
		local left = {}
		for _, pid in pids do
			if alive(pid) then
				table.insert(left, pid)
				local argv = if windows
					then { "powershell", "-NoProfile", "-NonInteractive", "-Command", `Stop-Process -Id {pid} -Force` }
					else { "kill", "-KILL", pid }
				pcall(process.run, argv, { stdio = "none" })
			end
		end
		return left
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

	-- story 037: the reporter's own case counts, summed, and the JSON report's per-file counts
	check(
		"the cases are counted from the reporter (pass.test has one case, fail.test two, one of them failing)",
		has(both.out, "Cases: 2 passed, 1 failed of 3"),
		both
	)
	local jsonFile = resolve(system.tmpdir(), `lute-tests-check-{os.time()}-{string.match(tostring({}), "%x+$") or ""}.json`)
	local counted = scoreboard("--root", fixtures, "--json", jsonFile, "std/")
	local report = if fs.exists(jsonFile) then json.deserialize(fs.readFileToString(jsonFile)) else nil
	if fs.exists(jsonFile) then
		fs.remove(jsonFile)
	end
	local perFile: { [string]: any } = {}
	for _, entry in if report then (report :: any).results else {} do
		perFile[entry.file] = entry
	end
	check(
		"--json gives each file's cases, passed and failed, and the run's sum",
		report ~= nil
			and (report :: any).cases == 3
			and (report :: any).casesPassed == 2
			and (report :: any).casesFailed == 1
			and perFile["std/pass.test.luau"].cases == 1
			and perFile["std/fail.test.luau"].cases == 2
			and perFile["std/fail.test.luau"].casesFailed == 1,
		counted
	)
	local dirsOnly = scoreboard("--root", fixtures, "--dirs", "batteries", "--at-least", "0")
	check(
		"--dirs limits the scope to the named folders under tests/",
		not has(dirsOnly.out, "std/pass") and not has(dirsOnly.out, "lute/hang") and has(dirsOnly.out, "batteries/gap.test.luau"),
		dirsOnly
	)

	-- `--gaps` names the list outright: the root's own gaps.json does not shadow it (scripts/lute-paired.luau relies on this)
	local noGaps = resolve(system.tmpdir(), `lute-tests-check-{os.time()}-{string.match(tostring({}), "%x+$") or ""}.gaps.json`)
	fs.writeStringToFile(noGaps, "{}")
	local overridden = scoreboard("--root", fixtures, "--gaps", noGaps, "batteries/gap.test")
	fs.remove(noGaps)
	check(
		"--gaps replaces the root's own list: a file that fails only its root-listed gap is FAIL under an empty list",
		overridden.code == 1 and has(overridden.out, "FAIL  batteries/gap.test.luau") and not has(overridden.out, "GAP "),
		overridden
	)
	local missingGaps = scoreboard("--root", fixtures, "--gaps", resolve(system.tmpdir(), "lute-tests-check-no-such.gaps.json"), "std/pass")
	check("--gaps naming no file is refused before any file runs", missingGaps.code == 2 and has(missingGaps.err, "--gaps file not found"), missingGaps)

	local pass = scoreboard("--root", fixtures, "std/pass")
	check("all passing exits 0", pass.code == 0 and has(pass.out, "Passing: 1 / 1"), pass)

	-- Windows: a neoc named by an extended-length path (`//?/F:/...`, which Lute's path module reads as relative) is run as
	-- spelled, not re-resolved against the working folder (scripts/lute-paired.luau hands the scoreboard its own operands)
	if windows and judged[2] ~= nil then
		local extended = "//?/" .. string.gsub(judged[2], string.char(92), "/")
		local viaExtended = scoreboard("--root", fixtures, "--neoc", extended, "std/pass")
		check(
			"an extended-length --neoc path is used as spelled",
			viaExtended.code == 0 and has(viaExtended.out, "PASS  std/pass.test.luau"),
			viaExtended
		)
	end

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

	local hang = scoreboard("--root", fixtures, "--timeout", "1", "hang.test")
	check(
		"a file that never ends is FAIL at its timeout, and is ended",
		hang.code == 1 and has(hang.out, "timed out after 1s") and not has(hang.err, "could not stop"),
		hang
	)

	local stubbornPids = pidFile()
	local stubborn = scoreboardWith(
		{ LUTE_TESTS_STUBBORN_PIDS = stubbornPids },
		"--root",
		fixtures,
		"--neoc",
		resolve(fixtures, "stubborn-neoc.sh"),
		"--timeout",
		"1",
		"hang.test"
	)
	local started = takePids(stubbornPids)
	local left = survivors(started)
	check(
		"a run that ignores SIGTERM and leaves its pipes held is ended, and the scoreboard returns within its bound",
		stubborn.code == 1
			and has(stubborn.out, "timed out after 1s")
			and not has(stubborn.err, "could not stop")
			and stubborn.seconds < 10
			and #started == 1
			and #left == 0,
		stubborn
	)
	if #started ~= 1 or #left > 0 then
		print(
			`      the run's processes: {table.concat(started, ", ")}; still running after the scoreboard: {table.concat(left, ", ")}`
		)
	end

	-- A kill that fails (no pkill, or process lookup denied) must not pass for one that worked, and a run that could
	-- not be ended must stop the files after it. Unix only: there the scoreboard finds `pkill` and `pgrep` on PATH, so
	-- broken ones can be put first. `hang` selects tests/lute/hang.test.luau and the file that sorts after it,
	-- tests/lute/hang_next.test.luau, which (as the stub neoc does when asked to run it) writes a marker if it ever runs.
	if not windows then
		local function marker(): string
			return pidFile() .. ".marker"
		end
		--- Runs the scoreboard over both hang files (the filter `hang` selects them, the stuck one first) with the
		--- fixture folder `broken` first on PATH and `extra` added to the environment; the run, the stuck run's process
		--- ids, and whether the file after it "ran" or "never started".
		local function stuckRun(broken: string, extra: { [string]: string }?): (Run, { string }, string)
			local brokenPids, nextMarker = pidFile(), marker()
			local env: { [string]: string } = {
				PATH = `{resolve(fixtures, broken)}:{process.env.PATH or ""}`,
				LUTE_TESTS_STUBBORN_PIDS = brokenPids,
				LUTE_TESTS_NEXT_MARKER = nextMarker,
			}
			for k, v in extra or {} do
				env[k] = v
			end
			local run = scoreboardWith(
				env,
				"--root",
				fixtures,
				"--neoc",
				resolve(fixtures, "stubborn-neoc.sh"),
				"--timeout",
				"1",
				"hang"
			)
			local started = takePids(brokenPids)
			survivors(started)
			local nextRan = fs.exists(nextMarker)
			if nextRan then
				fs.remove(nextMarker)
			end
			return run, started, if nextRan then "ran" else "never started"
		end
		local function brokenKill(exitCode: string?): (Run, { string }, string)
			return stuckRun("broken-kill", if exitCode then { LUTE_TESTS_BROKEN_KILL_EXIT = exitCode } else nil)
		end

		local broken, brokenStarted, brokenNext = brokenKill(nil)
		check(
			"a run the kill cannot end is reported on stderr, with what the kill said, and fails the scoreboard",
			broken.code == 1
				and has(broken.err, "could not stop lute/hang.test.luau after it timed out")
				and has(broken.err, "still carries it")
				and has(broken.err, "pkill -TERM exited 3")
				and not has(broken.out, "Passing:"),
			broken
		)
		check(
			"a run the kill cannot end stops the scoreboard: the file after it never starts",
			#brokenStarted == 1 and brokenNext == "never started" and not has(broken.out, "hang_next"),
			broken
		)

		-- Linux's `pkill` exits 1 both when nothing matched and when it matched processes it could not signal, saying so
		-- on stderr: that exit 1 must keep what it printed.
		local signalError, signalStarted, signalNext = brokenKill("1")
		check(
			"a kill that exits 1 with an error on stderr is reported with what it said, and fails the scoreboard",
			signalError.code == 1
				and has(signalError.err, "could not stop lute/hang.test.luau after it timed out")
				and has(signalError.err, "pkill -TERM exited 1: pkill: cannot signal: operation not permitted")
				and has(signalError.err, "pkill -KILL exited 1: pkill: cannot signal: operation not permitted")
				and has(signalError.err, "still carries it")
				and #signalStarted == 1
				and signalNext == "never started",
			signalError
		)

		-- A lookup that never answers (here a `pgrep` that sleeps) must not hold the scoreboard past its bound: it counts
		-- as not knowing, which fails loudly as a survivor does, and stops the file after it, as a survivor does. The
		-- kill is the real one, so the run itself is ended.
		local hung, hungStarted, hungNext = stuckRun("hung-lookup")
		check(
			"a process lookup that never answers is given up on within its grace and fails the scoreboard",
			hung.code == 1
				and has(hung.err, "could not stop lute/hang.test.luau after it timed out")
				and has(hung.err, "whether it still runs cannot be told (pgrep -f: pgrep did not answer within")
				and hung.seconds < 12,
			hung
		)
		check(
			"a process lookup that never answers stops the scoreboard: the file after it never starts",
			#hungStarted == 1 and hungNext == "never started" and not has(hung.out, "hang_next"),
			hung
		)

		-- A slow lookup that reports a survivor late in the grace (here a first `pgrep` that takes 1.6 s of the 2 s and
		-- names a process) must not settle it: the next lookup gets what is left of the grace, sees the run gone (the
		-- kill was the real one), and the scoreboard carries on to the file after it.
		local slowState = pidFile()
		local slow, slowStarted, slowNext = stuckRun("slow-lookup", { LUTE_TESTS_SLOW_LOOKUP_STATE = slowState })
		if fs.exists(slowState) then
			fs.remove(slowState)
		end
		check(
			"a survivor seen late in the grace is looked for again in what is left of it, and the run is seen to be gone",
			slow.code == 1
				and has(slow.out, "timed out after 1s")
				and not has(slow.err, "could not stop")
				and #slowStarted == 1
				and slowNext == "ran",
			slow
		)

		-- A follow-up lookup that stalls after one named a survivor reports both: the process last seen, and that the
		-- latest lookup did not answer in time. The scoreboard stops, as for any survivor.
		local stalledState = pidFile()
		local stalledRun, stalledStarted, stalledNext =
			stuckRun("stalled-follow-up", { LUTE_TESTS_STALLED_STATE = stalledState })
		if fs.exists(stalledState) then
			fs.remove(stalledState)
		end
		check(
			"a follow-up lookup that stalls reports the last survivor seen and that the latest lookup timed out, and stops the scoreboard",
			stalledRun.code == 1
				and has(stalledRun.err, "could not stop lute/hang.test.luau after it timed out")
				and has(stalledRun.err, "process 99999 still carries it")
				and has(stalledRun.err, "the latest lookup did not answer in time (pgrep -f: pgrep did not answer within")
				and #stalledStarted == 1
				and stalledNext == "never started",
			stalledRun
		)
	end

	for _, case in
		{
			{ { "--timeout" }, "--timeout needs a value" },
			{ { "--json" }, "--json needs a value" },
			{ { "--dirs" }, "--dirs needs a value" },
			{ { "--dirs", "std,../x" }, "--dirs needs folder names under tests/" },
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

	-- the completion record: the last line of a run that reached its verdict, only when the caller gave a nonce
	local recorded = scoreboard("--root", fixtures, "--nonce", "abc-123_X", "--at-least", "0", "std/pass")
	check(
		"a run given a nonce ends with its completion record, after the Passing line",
		recorded.code == 0 and string.match(recorded.out, "Passing: 1 / 1\n.*lute%-gate: done abc%-123_X\n$") ~= nil,
		recorded
	)
	local failedRecorded = scoreboard("--root", fixtures, "--nonce", "n1", "--at-least", "1", "std/")
	check(
		"a run that fails its floor still ends with its completion record",
		failedRecorded.code == 1 and string.match(failedRecorded.out, "lute%-gate: done n1\n$") ~= nil,
		failedRecorded
	)
	check(
		"a run without a nonce prints no completion record",
		not has(scoreboard("--root", fixtures, "--at-least", "0", "std/pass").out, "lute-gate: done"),
		pass
	)
	local badNonce = scoreboard("--root", fixtures, "--nonce", "no spaces!", "std/pass")
	check(
		"a nonce that is not a plain token is refused before any file runs",
		badNonce.code == 2 and not has(badNonce.out, "PASS") and not has(badNonce.out, "lute-gate: done"),
		badNonce
	)

	print(if failures > 0 then `\n{failures} check(s) failed` else "\nall checks pass")
	-- the completion record scripts/lute.sh waits for, a defensive check: Lute has been shown to end a run early with
	-- status 0 (.issues/lute/a-child-vm-call-can-end-the-run-early.md), so the launcher trusts only a run that ends with it
	if nonce ~= nil then
		print(`lute-gate: done {nonce}`)
	end
	process.exit(if failures > 0 then 1 else 0)
end

-- Lute v1.0.0 exits 0 when the main thread raises after it has yielded (neoc exits 1), and every process call yields,
-- so an error in the check could pass: catch it and exit 1.
local ok, err = xpcall(main, debug.traceback)
if not ok then
	print(`scripts/lute-tests.check.luau failed: {err}`)
	process.exit(1)
end

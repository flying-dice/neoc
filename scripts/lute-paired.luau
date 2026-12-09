-- The paired gate of story 037: Lute's own std and batteries test files, run one by one on Lute v1.0.0 and on neoc, from
-- the same checkout, compared file by file and case by case.
--
--   scripts/lute.sh run scripts/lute-paired.luau [--neoc path] [--root dir] [--json out.json] [--timeout seconds] [--nonce token]
--
-- It runs on the pinned Lute (scripts/lute.sh, scripts/lute.ps1) and refuses to run on anything else: the runtime that is
-- judged never judges itself. Per run:
--   1. Discovery: every `*.test.luau` file under <root>/tests/std and <root>/tests/batteries, recursively (nothing is a
--      list to edit; <root> is the pinned Lute checkout unless --root says otherwise).
--   2. Lute: `lute test <file>` for each file, from <root>, as the plan runs it; its `Results: P passed, F failed of T` line
--      and each `FAIL <case>` line are the counts. Then `lute test tests/std tests/batteries` once, whose total must equal
--      the sum of the files' (Lute's own finder, so a file this script's walk cannot see still shows as a missing count).
--   3. neoc: the scoreboard (scripts/lute-tests.luau, with `--dirs std,batteries`), which runs each file on neoc with the
--      shared driver, grants and timeouts, and writes each file's counts and failed cases to its --json report.
--   4. The verdict (`judge`). It fails closed: a file that either runtime did not run or did not finish, one whose reporter
--      printed no totals or totals that do not add up (a skipped or lost case), a zero-case file, any failed case on Lute, a
--      case count that differs between the runtimes, a failed case on neoc outside scripts/lute-tests.gaps.json, an
--      excepted case that passed (the list is stale), a listed exception for a file that never ran, a file one runtime
--      ran and the other did not, and a missing scoreboard report. The excepted cases are named under "Expected
--      exceptions", never counted as passes.
--   5. The public surface: scripts/lute-surface.probe.luau lists every member of each `@lute/*` module (name and type) on both
--      runtimes. A member only Lute has fails unless scripts/lute-surface.variances.json records it (`luau.typeofModule`,
--      `system.cpus`); a member only neoc has, a member of another type, and a recorded variance neoc has closed all fail.
-- Policy: the production gate, on the pinned checkout or on any other root, always applies the repository's canonical
-- baseline (scripts/lute-paired.baseline.txt: each pinned file and its case count, so a case removed from a file that is still
-- there fails too; a missing, empty or malformed one fails the gate) and the approved three
-- exceptions (scripts/lute-tests.gaps.json, held to them). A file inside the root never replaces them. A fixture's policy is
-- explicit and separate, `--policy <dir>` (`<dir>/gaps.json`, optional `<dir>/baseline.txt`), and the report says CUSTOM.
-- Exit status: 0 when every check holds, 1 otherwise, 2 when the command is used wrongly. The scoreboard (all of tests/std,
-- tests/lute and tests/batteries, the floor, the native `@lute/*` files) stays the wider measure; this is the pair.
-- Its checks are scripts/lute-paired.test.luau (the parsing and the verdict: every way it fails closed) and the CI step that runs it.

local fs = require("@std/fs")
local json = require("@std/json")
local path = require("@std/path")
local process = require("@lute/process")
local system = require("@lute/system")
local task = require("@lute/task")
local tooling = require("./tooling")

local paired = {}

--- The three neoc-only exceptions the pinned gate allows (decision 032: `typeofModule` needs Luau's type checker).
paired.APPROVED = {
	["std/luau.test.luau"] = {
		why = "decision 032, typeofModule is not built",
		cases = {
			"LuauTypeofModuleSuite.typeofModuleReturnsTable",
			"LuauTypeofModuleSuite.typeofModuleReturnsTypepackWithMultipleValues",
			"LuauTypeofModuleSuite.typeofModuleReturnsTypepackWithVariadicTail",
		},
	},
}

--- The folders under tests/ the pair covers.
paired.DIRS = { "std", "batteries" }

--- What one runtime reported for one file.
export type Side = {
	total: number,
	passed: number,
	failed: number,
	--- The full names of the cases listed as failed, in the reporter's order.
	failures: { string },
}

--- What the neoc scoreboard's JSON report holds for one file (the fields the verdict reads).
export type NeocEntry = {
	file: string,
	timedOut: boolean?,
	reason: string?,
	cases: number?,
	casesPassed: number?,
	casesFailed: number?,
	failedCases: { string }?,
}

export type Exceptions = { [string]: { why: string, cases: { string } } }

export type Input = {
	--- The files this script's own walk found, as `std/fs.test.luau`.
	discovered: { string },
	--- Lute's report for each file it ran to a verdict; a file it did not finish is a key in `luteWhy` instead.
	lute: { [string]: Side },
	luteWhy: { [string]: string },
	--- The total of one `lute test tests/std tests/batteries` run, when it produced one.
	luteAggregate: Side?,
	--- The scoreboard's entries (nil when it wrote no report), by file.
	neoc: { [string]: NeocEntry }?,
	--- What reading the scoreboard's report and exit status found wrong (`paired.readReport`, `paired.boardStatus`).
	neocProblems: { string }?,
	exceptions: Exceptions,
	--- The exceptions the pinned gate allows, exactly (nil for a root that brings its own list): any other set fails, so a
	--- fourth entry in the mutable list cannot accept a regression.
	approved: Exceptions?,
	--- True only for an explicitly supplied fixture policy (`--policy <dir>`), which replaces the canonical baseline and the
	--- approved exceptions and is named in the report. The production gate (nil) requires both, whatever root it runs on.
	custom: boolean?,
	--- Why the canonical baseline could not be read (missing, empty or malformed), when it could not.
	baselineProblem: string?,
	--- The files the pinned tree must hold (nil when none is recorded for the root): a file missing from the tree is a failure
	--- even though both runtimes would agree on the tree that is left.
	baseline: { string }?,
	--- The number of cases each baseline file holds (`paired.parseBaseline`'s third result). Both runtimes must run exactly that
	--- many in a baseline file; a file that is not in the baseline is discovered, run and judged without a pinned count.
	baselineCases: { [string]: number }?,
	--- The public `@lute/*` members each runtime listed (scripts/lute-surface.probe.luau), nil when a probe gave none, and the
	--- members neoc is allowed to lack, with why.
	surface: Surface?,
}

export type Surface = { lute: { string }?, neoc: { string }?, variances: { [string]: string } }

export type Verdict = {
	ok: boolean,
	problems: { string },
	lines: { string },
	files: number,
	luteCases: number,
	lutePassed: number,
	neocCases: number,
	neocPassed: number,
	exceptional: number,
	--- The files each runtime completed (it reported counts for them), failed or not.
	luteFiles: number,
	neocFiles: number,
	surfaceMembers: number,
	surfaceVariances: number,
}

local function strip(text: string): string
	local plain = string.gsub(text, "\27%[[%d;]*m", "")
	return (string.gsub(plain, "\r", ""))
end

--- What `lute test` printed: the totals of its last `Results:` line and the cases named on its `FAIL <case>` lines. Nil
--- when there is no such line (a file that did not load, a run that ended early) or its parts do not add up.
function paired.parseLute(output: string): Side?
	local total: number?, passed: number?, failed: number? = nil, nil, nil
	local failures: { string } = {}
	for _, line in tooling.lines(strip(output)) do
		local text = tooling.trim(line)
		local name = string.match(text, "^FAIL%s+(.+)$")
		if name then
			table.insert(failures, name)
			continue
		end
		local p, f, t = string.match(text, "^Results: (%d+) passed, (%d+) failed of (%d+)$")
		if p then
			passed, failed, total = tonumber(p), tonumber(f), tonumber(t)
		end
	end
	if total == nil or passed == nil or failed == nil or passed + failed ~= total then
		return nil
	end
	return { total = total :: number, passed = passed :: number, failed = failed :: number, failures = failures }
end

local function has(list: { string }, item: string): boolean
	return table.find(list, item) ~= nil
end

--- A count from the scoreboard's JSON report: a number, or nil for anything else (`json.null` is a truthy userdata).
local function num(value: any): number?
	return if typeof(value) == "number" then value else nil
end

local function names(list: { string }): string
	return table.concat(list, ", ")
end

--- The canonical baseline: each pinned file with the number of cases it holds (`std/fs.test.luau 16`, one per line), as
--- (files in order, why it cannot be used, cases by file). Unusable when there is no text (missing), no file in it (empty), a
--- line that is not `<std/ or batteries/ ...test.luau path> <positive whole number>` (malformed), or a file named twice.
--- Counts pin the content of a file that is still there, so a case removed or disabled in it cannot go green. Pure.
function paired.parseBaseline(text: string?): ({ string }?, string?, { [string]: number }?)
	if text == nil then
		return nil, "it is missing or unreadable", nil
	end
	local files: { string } = {}
	local cases: { [string]: number } = {}
	local n = 0
	for _, line in tooling.lines(text) do
		n += 1
		local trimmed = tooling.trim(line)
		if trimmed == "" then
			continue
		end
		local file, count = string.match(trimmed, "^(%S+)%s+(%d+)$")
		local number = tonumber(count)
		if
			file == nil
			or number == nil
			or number < 1
			or not string.match(file, "^[%w_.-]+/[%w_./-]+%.test%.luau$")
			or not (string.match(file, "^std/") or string.match(file, "^batteries/"))
			or string.find(file, "..", 1, true)
		then
			return nil, `line {n} is not '<std/ or batteries/ *.test.luau path> <cases>': {trimmed}`, nil
		end
		if cases[file] ~= nil then
			return nil, `line {n} repeats {file}`, nil
		end
		cases[file] = number :: number
		table.insert(files, file)
	end
	if #files == 0 then
		return nil, "it names no file", nil
	end
	return files, nil, cases
end

--- The scoreboard's report as rows by file, and what is wrong with it: a file reported twice (the later row would hide the
--- earlier), a row with no file, a `total` that is not the number of rows. Pure.
function paired.readReport(report: any): ({ [string]: NeocEntry }?, { string })
	local problems: { string } = {}
	if typeof(report) ~= "table" or typeof(report.results) ~= "table" then
		return nil, { "neoc's scoreboard report has no results" }
	end
	local rows: { [string]: NeocEntry } = {}
	local count = 0
	for _, entry in report.results do
		count += 1
		if typeof(entry) ~= "table" or typeof(entry.file) ~= "string" then
			table.insert(problems, `neoc's scoreboard report has a row with no file (row {count})`)
		elseif rows[entry.file] ~= nil then
			table.insert(problems, `neoc's scoreboard report lists {entry.file} twice`)
		else
			rows[entry.file] = entry
		end
	end
	if num(report.total) ~= count then
		table.insert(problems, `neoc's scoreboard report says {tostring(num(report.total))} files but holds {count} rows`)
	end
	return rows, problems
end

--- Why a run's exit status cannot be trusted, or nil when it ran to a clean exit 0 (a process that ended by a signal can
--- report exit code 0, and Lute has been shown to end a run early that way).
function paired.boardStatus(what: string, exitcode: number?, signal: any): string?
	if signal ~= nil then
		return `{what} was ended by signal {tostring(signal)}`
	end
	if exitcode ~= 0 then
		return `{what} exited {tostring(exitcode)}`
	end
	return nil
end

--- Whether two exception lists hold the same files and cases.
local function sameExceptions(a: Exceptions, b: Exceptions): boolean
	local function flat(list: Exceptions): { string }
		local out = {}
		for file, entry in list do
			if typeof(file) == "string" then
				for _, name in entry.cases do
					table.insert(out, `{file}::{name}`)
				end
			end
		end
		table.sort(out)
		return out
	end
	return table.concat(flat(a), "|") == table.concat(flat(b), "|")
end

--- The verdict over what both runtimes reported. Pure: no process, no file.
function paired.judge(input: Input): Verdict
	local problems: { string } = {}
	local lines: { string } = {}
	local exceptions = input.exceptions
	local verdict = {
		ok = false,
		problems = problems,
		lines = lines,
		files = #input.discovered,
		luteCases = 0,
		lutePassed = 0,
		neocCases = 0,
		neocPassed = 0,
		exceptional = 0,
		luteFiles = 0,
		neocFiles = 0,
		surfaceMembers = 0,
		surfaceVariances = 0,
	}
	local function problem(text: string)
		table.insert(problems, text)
	end

	if #input.discovered == 0 then
		problem("no test file was discovered under tests/std or tests/batteries")
	end
	local expectedFile: { [string]: boolean } = {}
	for _, file in input.discovered do
		expectedFile[file] = true
	end
	if not input.custom then
		-- the production gate never runs without its canonical baseline and its approved exceptions, on any root
		if input.baselineProblem then
			problem(`the canonical baseline scripts/lute-paired.baseline.txt cannot be used: {input.baselineProblem}`)
		elseif input.baseline == nil or #input.baseline == 0 then
			problem("the canonical baseline scripts/lute-paired.baseline.txt was not given: nothing says which files must be present")
		end
		if input.approved == nil then
			problem("the approved exceptions were not given to the production gate")
		end
	end
	local pinned = input.baselineCases or {}
	for _, file in input.baseline or {} do
		if pinned[file] == nil and not input.custom then
			problem(`the pinned test file {file} has no case count in the baseline`)
		end
		if not expectedFile[file] then
			problem(`the pinned test file {file} is missing from the tree: nothing was run for it on either runtime`)
		end
	end
	if input.approved ~= nil and not sameExceptions(exceptions, input.approved) then
		problem("scripts/lute-tests.gaps.json is not the three approved neoc exceptions (LuauTypeofModuleSuite.typeofModule*): a changed list is not accepted by this gate")
	end
	for _, text in input.neocProblems or {} do
		problem(text)
	end
	for file in exceptions do
		-- (a deserialized JSON object also carries a non-string marker key on both runtimes)
		if typeof(file) == "string" and not expectedFile[file] then
			problem(`scripts/lute-tests.gaps.json lists {file}, which was not run: remove the entry`)
		end
	end
	local neoc = input.neoc
	if neoc == nil then
		problem("neoc's scoreboard wrote no report: no neoc result can be trusted")
	else
		for file in neoc do
			if not expectedFile[file] then
				problem(`neoc ran {file}, which Lute's side did not discover`)
			end
		end
	end

	local expectedCases = 0
	for _, file in input.discovered do
		local mine = input.lute[file]
		local entry = if neoc then neoc[file] else nil
		local why: { string } = {}
		if neoc == nil then
			-- no report at all is a failure of every file, never a PAIR or an EXCP
			table.insert(why, "neoc's report is missing")
		end
		-- Lute
		if mine == nil then
			table.insert(why, `Lute did not complete it: {input.luteWhy[file] or "no result"}`)
		elseif mine.total == 0 then
			table.insert(why, "Lute ran no case")
		elseif mine.failed > 0 then
			table.insert(why, `Lute failed {mine.failed} case(s): {names(mine.failures)}`)
		elseif #mine.failures ~= 0 then
			table.insert(why, `Lute listed failures it did not count: {names(mine.failures)}`)
		end
		-- the pinned case count of a baseline file: a case removed or disabled in a file that is still there must not go green
		local count = pinned[file]
		if count ~= nil then
			if mine ~= nil and mine.total ~= count then
				table.insert(why, `Lute ran {mine.total} cases, the pinned baseline says {count}`)
			end
			if entry ~= nil and num(entry.cases) ~= nil and entry.cases ~= count then
				table.insert(why, `neoc ran {entry.cases} cases, the pinned baseline says {count}`)
			end
		end
		-- neoc
		local failedOnNeoc: { string } = {}
		local expected = if exceptions[file] then exceptions[file].cases else {}
		if neoc ~= nil then
			if entry == nil then
				table.insert(why, "neoc did not run it")
			elseif entry.timedOut == true then
				table.insert(why, "neoc timed out")
			elseif num(entry.cases) == nil or num(entry.casesPassed) == nil or num(entry.casesFailed) == nil then
				table.insert(why, `neoc reported no case counts: {entry.reason or "no reason given"}`)
			elseif entry.cases == 0 then
				table.insert(why, "neoc ran no case")
			else
				failedOnNeoc = if typeof(entry.failedCases) == "table" then entry.failedCases :: { string } else {}
				local distinct: { [string]: boolean } = {}
				for _, name in failedOnNeoc do
					distinct[name] = true
				end
				local listed = 0
				for _ in distinct do
					listed += 1
				end
				if listed ~= entry.casesFailed then
					table.insert(why, `neoc counts {entry.casesFailed} failed but names {listed}: {names(failedOnNeoc)}`)
				end
				local unexpected = {}
				for _, name in failedOnNeoc do
					if not has(expected, name) then
						table.insert(unexpected, name)
					end
				end
				if #unexpected > 0 then
					table.insert(why, `neoc fails outside its exceptions: {names(unexpected)}`)
				end
				local stale = {}
				for _, name in expected do
					if not has(failedOnNeoc, name) then
						table.insert(stale, name)
					end
				end
				if #stale > 0 then
					table.insert(why, `excepted cases that now pass (remove them from scripts/lute-tests.gaps.json): {names(stale)}`)
				end
				if mine ~= nil and mine.total > 0 and entry.cases ~= mine.total then
					table.insert(why, `case counts differ: Lute {mine.total}, neoc {entry.cases}`)
				end
			end
		end
		if mine then
			verdict.luteCases += mine.total
			verdict.lutePassed += mine.passed
			verdict.luteFiles += 1
		end
		local neocCases, neocPassed = if entry then num(entry.cases) else nil, if entry then num(entry.casesPassed) else nil
		if neocCases and neocPassed then
			verdict.neocCases += neocCases
			verdict.neocPassed += neocPassed
			verdict.neocFiles += 1
			if #why == 0 then
				verdict.exceptional += #expected
				expectedCases += #expected
			end
		end
		local luteCol = if mine then `{mine.passed}/{mine.total}` else "-"
		local neocCol = if neocCases and neocPassed then `{neocPassed}/{neocCases}` else "-"
		if #why > 0 then
			table.insert(lines, `FAIL  {file}  lute {luteCol}  neoc {neocCol}  {table.concat(why, "; ")}`)
			problem(`{file}: {table.concat(why, "; ")}`)
		elseif #expected > 0 then
			table.insert(lines, `EXCP  {file}  lute {luteCol}  neoc {neocCol}  ({#expected} expected exception(s))`)
		else
			table.insert(lines, `PAIR  {file}  lute {luteCol}  neoc {neocCol}`)
		end
	end

	if input.luteAggregate == nil then
		problem("`lute test tests/std tests/batteries` gave no totals: Lute's own file discovery cannot be compared")
	elseif input.luteAggregate.failed > 0 or #input.luteAggregate.failures > 0 then
		problem(
			`Lute's own discovery (lute test tests/std tests/batteries) fails {input.luteAggregate.failed} case(s): {names(input.luteAggregate.failures)}`
		)
	elseif input.luteAggregate.total ~= verdict.luteCases then
		problem(
			`Lute's own discovery runs {input.luteAggregate.total} cases, the files run one by one give {verdict.luteCases}: a test file is missing from one of them`
		)
	end

	-- the public surface: the members of every `@lute/*` module, by name and type
	local surface = input.surface
	if surface ~= nil then
		local function members(list: { string }?): { [string]: string }?
			if list == nil then
				return nil
			end
			local map: { [string]: string } = {}
			for _, line in list do
				local name, kind = string.match(line, "^(.-):([%w]+)$")
				if name then
					map[name] = kind
				end
			end
			return map
		end
		local mine, theirs = members(surface.lute), members(surface.neoc)
		if mine == nil or theirs == nil or next(mine) == nil or next(theirs) == nil then
			problem("the public-surface probe gave no members on one runtime: the `@lute/*` surfaces cannot be compared")
		else
			local variances = surface.variances
			-- a module either side could not load is a failure in itself, never a member both sides "have"
			for _, side in { { "Lute", mine }, { "neoc", theirs } } do
				for name, kind in side[2] :: { [string]: string } do
					if kind == "unavailable" then
						problem(`the {name} module is unavailable on {side[1]}: its public members cannot be compared`)
					end
				end
			end
			for name, kind in mine do
				local other = theirs[name]
				if other == nil then
					if variances[name] then
						verdict.surfaceVariances += 1
					else
						problem(`public member {name} ({kind}) is on Lute and missing on neoc, and no variance is recorded for it`)
					end
				elseif other ~= kind then
					problem(`public member {name} is {kind} on Lute and {other} on neoc`)
				elseif variances[name] then
					problem(`scripts/lute-surface.variances.json lists {name}, which neoc now has: remove the entry`)
				end
			end
			for name, kind in theirs do
				if mine[name] == nil then
					problem(`public member {name} ({kind}) is on neoc and not on Lute`)
				end
			end
			for name in variances do
				if typeof(name) == "string" and mine[name] == nil then
					problem(`scripts/lute-surface.variances.json lists {name}, which Lute does not have: remove the entry`)
				end
			end
			for _ in mine do
				verdict.surfaceMembers += 1
			end
		end
	end

	local failed = #problems > 0
	verdict.ok = not failed
	table.insert(lines, "")
	table.insert(lines, `Files: {verdict.files} discovered`)
	table.insert(
		lines,
		`Lute: {verdict.lutePassed} passed of {verdict.luteCases} cases, {verdict.luteFiles} of {verdict.files} files completed`
	)
	table.insert(
		lines,
		`neoc: {verdict.neocPassed} passed of {verdict.neocCases} cases, {verdict.neocFiles} of {verdict.files} files completed, {verdict.exceptional} expected exception(s) not counted as passes`
	)
	if input.custom then
		table.insert(lines, "Policy: CUSTOM fixture policy (--policy): the canonical baseline and the approved exceptions were not applied")
	end
	if surface ~= nil then
		table.insert(
			lines,
			`Public @lute/* members: {verdict.surfaceMembers} on Lute, {verdict.surfaceVariances} missing on neoc with a recorded variance`
		)
		local names = {}
		for name in surface.variances do
			if typeof(name) == "string" then
				table.insert(names, name)
			end
		end
		table.sort(names)
		for _, name in names do
			table.insert(lines, `  {name}: {surface.variances[name]}`)
		end
	end
	if expectedCases > 0 then
		table.insert(lines, "Expected exceptions (neoc only):")
		for _, file in input.discovered do
			local entry = exceptions[file]
			if entry then
				for _, name in entry.cases do
					table.insert(lines, `  {file}: {name} ({entry.why})`)
				end
			end
		end
	end
	table.insert(lines, if failed then `Paired: FAIL ({#problems} problem(s))` else `Paired: PASS ({verdict.files} files, {verdict.luteCases} cases on each runtime)`)
	return verdict
end

-- ---- the command ----

local windows = string.lower(system.os) == "windows_nt"

local function usage(message: string): never
	tooling.eprint(
		`{message}\nusage: scripts/lute.sh run scripts/lute-paired.luau [--neoc path] [--root dir] [--policy dir] [--json out.json] [--timeout seconds] [--nonce token]`
	)
	return process.exit(2)
end

--- Waits for `done()` for up to `seconds`; whether it was done.
local function within(done: () -> boolean, seconds: number): boolean
	local started = os.clock()
	while not done() do
		if os.clock() - started >= seconds then
			return false
		end
		task.wait(0.01)
	end
	return true
end

function paired.main(): number
	local script = tooling.slashes(process.args[1])
	local dir = string.match(script, "^(.*)/[^/]*$") or "."
	local repo = tooling.normalize(`{if tooling.isAbsolute(dir) then dir else `{tooling.slashes(process.cwd())}/{dir}`}/..`)
	local runtime = process.execPath()
	local runtimeName = string.lower(string.match(tooling.slashes(runtime), "([^/]*)$") or runtime)
	if string.find(runtimeName, "neoc", 1, true) then
		usage("run this gate with the pinned Lute (scripts/lute.sh): the runtime under test does not judge itself")
	end
	-- the build's own target folder when Cargo is told one, else the repository's
	local targetDir = tooling.slashes(process.env.CARGO_TARGET_DIR or "")
	if targetDir == "" then
		targetDir = "target"
	end
	if not tooling.isAbsolute(targetDir) then
		targetDir = `{repo}/{targetDir}`
	end
	local neocPath = `{targetDir}/debug/neoc{if windows then ".exe" else ""}`
	local root = `{repo}/crates/neoc-vm-lute/lute`
	--- An operand as an absolute path: relative to the working folder, in forward slashes, UNC and drive kept (Windows hosts).
	local function absolute(operand: string): string
		local given = tooling.slashes(operand)
		return tooling.normalize(if tooling.isAbsolute(given) then given else `{tooling.slashes(process.cwd())}/{given}`)
	end
	local policyDir: string? = nil
	local jsonPath: string? = nil
	local timeoutS = 120
	local nonce: string? = nil
	local args = table.move(process.args, 2, #process.args, 1, {})
	local i = 1
	while i <= #args do
		local arg = args[i]
		local function operand(): string
			i += 1
			local value = args[i]
			if value == nil or string.sub(value, 1, 2) == "--" then
				usage(`{arg} needs a value`)
			end
			return value
		end
		if arg == "--neoc" then
			neocPath = absolute(operand())
		elseif arg == "--root" then
			root = absolute(operand())
		elseif arg == "--policy" then
			policyDir = absolute(operand())
		elseif arg == "--json" then
			jsonPath = operand()
		elseif arg == "--timeout" then
			local value = operand()
			local n = tonumber(value)
			if n == nil or n ~= n or n <= 0 or n == math.huge then
				usage(`--timeout needs a positive number of seconds, not {json.serialize(value)}`)
			end
			timeoutS = n :: number
		elseif arg == "--nonce" then
			local value = operand()
			if not string.match(value, "^[%w_-]+$") then
				usage(`--nonce needs a token of letters, digits, - and _, not {json.serialize(value)}`)
			end
			nonce = value
		else
			usage(`unknown argument {arg}`)
		end
		i += 1
	end
	local function finish(code: number): number
		if nonce ~= nil then
			print(`lute-gate: done {nonce}`)
		end
		return process.exit(code)
	end
	if not fs.exists(neocPath) then
		tooling.eprint(`neoc not found at {neocPath}; build it with: cargo build -p neoc (or pass --neoc <path>)`)
		return process.exit(2)
	end
	if not fs.exists(`{root}/tests`) then
		tooling.eprint(`no tests folder in {root}; run: git submodule update --init crates/neoc-vm-lute/lute`)
		return process.exit(2)
	end

	-- 1. discovery
	local discovered: { string } = {}
	for _, dir in paired.DIRS do
		for _, rel in tooling.walk(`{root}/tests/{dir}`) do
			if tooling.endsWith(rel, ".test.luau") then
				table.insert(discovered, `{dir}/{rel}`)
			end
		end
	end
	table.sort(discovered)

	-- 2. Lute, file by file and then in one run
	--- One `lute test` run on `targets`, given `timeoutS`: its parsed result, or why it has none.
	local function luteRun(targets: { string }): (Side?, string?)
		local argv = { runtime, "test" }
		for _, t in targets do
			table.insert(argv, t)
		end
		local outcome: { ok: boolean, value: any }? = nil
		task.spawn(function()
			local ok, value = pcall(process.run, argv, { cwd = root })
			outcome = { ok = ok, value = value }
		end)
		if not within(function()
			return outcome ~= nil
		end, timeoutS) then
			-- Lute's `process.run` cannot kill the child, so a run that outlives its timeout ends the gate.
			tooling.eprint(`lute test {table.concat(targets, " ")} did not finish within {timeoutS}s; the gate stops and fails`)
			process.exit(1)
		end
		local done = outcome :: { ok: boolean, value: any }
		if not done.ok then
			return nil, `could not be started: {tostring(done.value)}`
		end
		local result = done.value
		if result.signal ~= nil then
			-- a signal can come with exit code 0 (Lute has been shown to end a run early that way): never a result
			return nil, `ended by signal {tostring(result.signal)} (exit {result.exitcode})`
		end
		local side = paired.parseLute(`{result.stdout}\n{result.stderr}`)
		if side == nil then
			return nil, `no 'Results:' line (exit {result.exitcode})`
		end
		if (side.failed == 0) ~= (result.exitcode == 0) then
			return nil, `exit status {result.exitcode} disagrees with {side.failed} failed case(s)`
		end
		return side, nil
	end

	local lute: { [string]: Side } = {}
	local luteWhy: { [string]: string } = {}
	for _, file in discovered do
		local side, why = luteRun({ `tests/{file}` })
		if side then
			lute[file] = side
		else
			luteWhy[file] = why or "no result"
		end
	end
	local aggregate = luteRun({ "tests/std", "tests/batteries" })

	-- The policy: which files must be present and which neoc failures are accepted. Production, on the pinned checkout or on any
	-- other root (a clean checkout of the same pin included), is the repository's canonical pair: scripts/lute-paired.baseline.txt
	-- and scripts/lute-tests.gaps.json held to the approved three. A file in the root (`gaps.json`, `paired-baseline.txt`) is
	-- never read, so a root cannot shadow the checks. A fixture's own policy is a separate, explicit act: `--policy <dir>` reads
	-- `<dir>/gaps.json` and, if there, `<dir>/baseline.txt`, and the report says the policy is custom.
	local gapsPath = `{repo}/scripts/lute-tests.gaps.json`
	local baselinePath = `{repo}/scripts/lute-paired.baseline.txt`
	if policyDir then
		gapsPath = `{policyDir}/gaps.json`
		baselinePath = `{policyDir}/baseline.txt`
		if not fs.exists(gapsPath) then
			usage(`--policy needs a folder holding gaps.json, and {policyDir} has none`)
		end
	end
	local gapsText = tooling.read(gapsPath)
	local gapsOk, gapsValue = pcall(json.deserialize, gapsText or "")
	if policyDir and (gapsText == nil or not gapsOk or typeof(gapsValue) ~= "table") then
		usage(`{gapsPath} is not a JSON object of expected exceptions`)
	end
	-- (a canonical list that cannot be read is no list: it differs from the approved three, which fails the gate)
	local exceptions: Exceptions = if gapsOk and typeof(gapsValue) == "table" then gapsValue :: any else {}
	local baseline, baselineProblem, baselineCases = paired.parseBaseline(tooling.read(baselinePath))
	if policyDir then
		if baselineProblem and fs.exists(baselinePath) then
			usage(`{baselinePath} cannot be used: {baselineProblem}`)
		end
		baselineProblem = nil
	end

	-- 3. neoc, through the scoreboard
	local tmp = tooling.mktemp("lute-paired")
	local reportPath = `{tmp}/neoc.json`
	local board = tooling.run({
		runtime,
		"run",
		`{repo}/scripts/lute-tests.luau`,
		"--neoc",
		neocPath,
		"--root",
		root,
		"--dirs",
		table.concat(paired.DIRS, ","),
		"--gaps",
		gapsPath,
		"--json",
		reportPath,
		"--timeout",
		tostring(timeoutS),
	}, { cwd = repo })
	local neoc: { [string]: NeocEntry }? = nil
	local neocProblems: { string } = {}
	local text = tooling.read(reportPath)
	if text ~= nil then
		local ok, report = pcall(json.deserialize, text)
		if ok then
			neoc, neocProblems = paired.readReport(report)
		else
			table.insert(neocProblems, "neoc's scoreboard report is not JSON")
		end
	end
	local boardWhy = paired.boardStatus("neoc's scoreboard", board.exitcode, board.signal)
	if boardWhy then
		table.insert(neocProblems, boardWhy)
	end
	tooling.rmrf(tmp)
	if board.exitcode == 2 then
		tooling.eprint(`the scoreboard was refused: {tooling.trim(board.stderr)}`)
		return finish(1)
	end

	-- 3b. the public surface, on both runtimes (the probe, unchanged on each)
	local probe = `{repo}/scripts/lute-surface.probe.luau`
	local function listing(argv: { string }, env: { [string]: string }?): { string }?
		local ran = tooling.run(argv, { cwd = repo, env = env })
		if not ran.ok or ran.exitcode ~= 0 then
			return nil
		end
		return tooling.lines(ran.stdout)
	end
	local modules = {}
	for _, rel in tooling.walk(`{root}/definitions`) do
		if tooling.endsWith(rel, ".luau") then
			table.insert(modules, `@lute/{string.gsub(string.gsub(rel, "%.luau$", ""), "/init$", "")}`)
		end
	end
	table.sort(modules)
	local surfaceLute = listing({ runtime, "run", probe })
	local surfaceNeoc = listing({ neocPath, "run", "--no-prompt", probe }, { NEOC_ALLOW = table.concat(modules, ",") })
	local variancesPath = `{repo}/scripts/lute-surface.variances.json`
	local variances: { [string]: string } = if fs.exists(variancesPath) then json.deserialize(fs.readFileToString(variancesPath)) :: any else {}

	-- 4. the verdict
	local verdict = paired.judge({
		discovered = discovered,
		lute = lute,
		luteWhy = luteWhy,
		luteAggregate = aggregate,
		neoc = neoc,
		neocProblems = neocProblems,
		exceptions = exceptions,
		approved = if policyDir then nil else paired.APPROVED,
		custom = policyDir ~= nil,
		baselineProblem = baselineProblem,
		baseline = baseline,
		baselineCases = baselineCases,
		surface = { lute = surfaceLute, neoc = surfaceNeoc, variances = variances },
	})
	for _, line in verdict.lines do
		print(line)
	end
	if not verdict.ok then
		print("")
		print("Problems:")
		for _, line in verdict.problems do
			print(`  {line}`)
		end
		if board.stdout ~= "" then
			print("")
			print("neoc scoreboard output:")
			print(tooling.trim(board.stdout))
		end
	end
	if jsonPath then
		fs.writeStringToFile(
			jsonPath,
			json.serialize({
				ok = verdict.ok,
				policy = if policyDir then "custom" else "canonical",
				files = verdict.files,
				lute = { cases = verdict.luteCases, passed = verdict.lutePassed },
				neoc = { cases = verdict.neocCases, passed = verdict.neocPassed, expectedExceptions = verdict.exceptional },
				surface = { members = verdict.surfaceMembers, variances = verdict.surfaceVariances },
				problems = verdict.problems,
				lines = verdict.lines,
			}, true) .. "\n"
		)
	end
	return finish(if verdict.ok then 0 else 1)
end

if tooling.isMain("lute-paired.luau") then
	-- Lute v1.0.0 exits 0 when the main thread raises after it has yielded: catch that and exit 1.
	local ok, err = xpcall(paired.main, debug.traceback)
	if not ok then
		tooling.eprint(`scripts/lute-paired.luau failed: {err}`)
		process.exit(1)
	end
end

return paired

-- Scoreboard for story 030: run Lute's own test files on neoc.
--
--   scripts/lute.sh run scripts/lute-tests.luau [--neoc path] [--root dir] [--json out.json] [--timeout seconds] [--at-least n] [filter...]
--
-- Repository tooling is Luau (story 030, "Decisions made along the way"): this runs on the pinned Lute
-- (scripts/lute.sh, scripts/lute.ps1), which stays the runner for this gate because it judges neoc, and it runs
-- unchanged on neoc too (`neoc run --allow <the @lute modules> scripts/lute-tests.luau -- [args]`).
--
-- Mirrors `lute test` (crates/neoc-vm-lute/lute/lute/cli/commands/test/init.luau) for ONE file per process:
--   cwd = the root (the Lute checkout unless --root says otherwise); load the file; take test._registered();
--   runner.run; reporter.simple; exit 1 if any case failed, else 0.
-- Where it differs from `lute test`:
--   - Lute loads the file with @std/luau loadModule; here it is `require("./tests/...")`, which neoc resolves by
--     Luau's require-by-string (the driver, scripts/lute-tests.driver.luau).
--   - Lute runs ALL files in one process, so suites share state; here each file gets its own process
--     (isolation and a per-file timeout) so one file cannot hide or hang another.
--   - The report is the plain `@std/test/reporter` (`simple`), not the CLI's coloured one.
--   - Lute's CLI args (--suite, --case, --list) and `snapshots` are not mirrored.
--   - neoc grants modules and Lute does not: the run allows every native module Lute offers (each `@lute/*` its
--     `definitions` folder declares) through `NEOC_ALLOW`, which the `neoc` processes a test starts inherit (decision 030).
--   - The process's stdin is a pipe nothing writes to (Lute v1.0.0's `process.run` has no way to close it).
-- The scope is the files under <root>/tests/{std,lute,batteries}; Lute's tests/cli exercises the `lute` binary itself.
-- Expected gaps: a file may fail only the cases a decision leaves unbuilt (decision 032: `std/luau`'s
-- `LuauTypeofModuleSuite` typeofModule cases). They are listed by file and full case name in
-- scripts/lute-tests.gaps.json (for another --root, its own gaps.json, if any). A file whose failed cases are all
-- listed for it is GAP, not FAIL; one that fails any other case, or fails without the reporter naming every failure
-- its `Failed: n` total counts, is FAIL; a listed case that passes is reported as a stale gap to remove from the list.
-- Exit status: 0 when every selected file passes or is GAP, 1 when one fails, 2 when the command is used wrongly. With
-- `--at-least n` (CI passes the floor in scripts/lute-tests.floor), 0 when at least n pass and none fails, 1 when fewer
-- pass or any file fails (a GAP that turns FAIL included): a regression from the recorded count fails, and more
-- passing is welcome (raise the floor with it).
-- A file that outlives `--timeout` gets SIGTERM (neoc's graceful shutdown), then SIGKILL after a grace, and is given up
-- on a grace after that, so nothing holds the run past timeout + 2 x GRACE. Lute v1.0.0's `process.run` returns no
-- process id and cannot kill, so each run's driver carries a unique token in a trailing comment and the signal is
-- sent to the process whose command line holds it (`pkill -f` on Unix, `Stop-Process` through PowerShell on Windows).
-- Lute v1.0.0 cannot write to stderr either, so the few messages that go there are written by a child shell.
-- Its own acceptance check is scripts/lute-tests.check.luau, over the fixtures in scripts/lute-tests.fixtures.

local fs = require("@std/fs")
local json = require("@std/json")
local path = require("@std/path")
local process = require("@lute/process")
local system = require("@lute/system")
local task = require("@lute/task")

local windows = string.lower(system.os) == "windows_nt"

--- Forward slashes, as the scoreboard prints paths on every platform.
local function slashes(p: string): string
	return (string.gsub(p, "\\", "/"))
end

local function resolve(...: string): string
	return path.format(path.resolve(...))
end

local function relative(from: string, to: string): string
	return slashes(path.format(path.relative(from, to)))
end

-- The script's own path is args[1] under both `lute run` and `neoc run`.
local repo = resolve(path.dirname(process.args[1]), "..")
local lute = resolve(repo, "crates/neoc-vm-lute/lute")

--- Writes a line to stderr. Lute v1.0.0 has no stderr writer, so a child shell writes it, handed the text in its
--- environment so nothing is quoted; if no shell can be started, the line goes to stdout rather than nowhere.
local function eprint(message: string)
	local argv = if windows
		then { "powershell", "-NoProfile", "-NonInteractive", "-Command", "[Console]::Error.WriteLine($env:LUTE_TESTS_MESSAGE)" }
		else { "sh", "-c", 'printf "%s\\n" "$LUTE_TESTS_MESSAGE" >&2' }
	local ok = pcall(process.run, argv, { stdio = "inherit", env = { LUTE_TESTS_MESSAGE = message } })
	if not ok then
		print(message)
	end
end

--- The scoreboard itself, run under a guard (below).
local function main()
	local USAGE =
		"usage: scripts/lute.sh run scripts/lute-tests.luau [--neoc path] [--root dir] [--json out.json] [--timeout seconds] [--at-least n] [filter...]"

	local function usage(message: string): never
		eprint(`{message}\n{USAGE}`)
		return process.exit(2)
	end

	local function quote(text: string): string
		return json.serialize(text)
	end

	--- Every file under `dir` (recursively), by its path relative to `dir` with forward slashes, that `keep` accepts.
	local function walk(dir: string, prefix: string, keep: (string) -> boolean, into: { string })
		if not fs.exists(dir) then
			return
		end
		for _, entry in fs.listDirectory(dir) do
			local rel = prefix .. entry.name
			if entry.type == "dir" then
				walk(`{dir}/{entry.name}`, `{rel}/`, keep, into)
			elseif keep(rel) then
				table.insert(into, rel)
			end
		end
	end

	local function endsWith(text: string, suffix: string): boolean
		return string.sub(text, -#suffix) == suffix
	end

	local function startsWith(text: string, prefix: string): boolean
		return string.sub(text, 1, #prefix) == prefix
	end

	--- Every native module Lute offers, by the name neoc grants it under: one per file of Lute's `definitions` folder
	--- (`net/client.luau` is `@lute/net/client`, `net/init.luau` is `@lute/net`), comma-separated as `NEOC_ALLOW` takes them.
	local function luteModules(): string
		local files = {}
		walk(`{lute}/definitions`, "", function(f)
			return endsWith(f, ".luau")
		end, files)
		local names = {}
		for _, file in files do
			local name = string.gsub(string.gsub(file, "%.luau$", ""), "/init$", "")
			table.insert(names, `@lute/{name}`)
		end
		table.sort(names)
		return table.concat(names, ",")
	end
	local LUTE_MODULES = luteModules()

	--- How long a file gets after SIGTERM before SIGKILL, and after SIGKILL before it is given up on, in seconds.
	local GRACE = 2
	--- How often a running file is looked at, in seconds.
	local POLL = 0.01

	local args = table.move(process.args, 2, #process.args, 1, {})
	local neoc = resolve(repo, if windows then "target/debug/neoc.exe" else "target/debug/neoc")
	local root = lute
	local jsonPath: string? = nil
	local timeoutS = 30
	local atLeast: number? = nil
	local filters: { string } = {}

	local function finite(n: number?): boolean
		return n ~= nil and n == n and n ~= math.huge and n ~= -math.huge
	end

	local i = 1
	while i <= #args do
		local arg = args[i]
		local function operand(): string
			i += 1
			local value = args[i]
			if value == nil or startsWith(value, "--") then
				usage(`{arg} needs a value`)
			end
			return value
		end
		if arg == "--neoc" then
			neoc = resolve(operand())
		elseif arg == "--root" then
			root = resolve(operand())
		elseif arg == "--json" then
			jsonPath = operand()
		elseif arg == "--timeout" then
			local value = operand()
			local n = tonumber(value)
			if string.match(value, "^%s*$") or not finite(n) or (n :: number) <= 0 then
				usage(`--timeout needs a positive number of seconds, not {quote(value)}`)
			end
			timeoutS = n :: number
		elseif arg == "--at-least" then
			local value = operand()
			if not string.match(value, "^%s*%d+%s*$") then
				usage(`--at-least needs a whole number of files, not {quote(value)}`)
			end
			atLeast = tonumber((string.match(value, "%d+")))
		elseif startsWith(arg, "--") then
			usage(`unknown option {arg}`)
		else
			table.insert(filters, arg)
		end
		i += 1
	end

	if not fs.exists(neoc) then
		eprint(`neoc not found at {neoc}; build it with: cargo build -p neoc (or pass --neoc <path>)`)
		process.exit(2)
	end
	if not fs.exists(`{root}/tests`) then
		eprint(
			if root == lute
				then "Lute checkout missing; run: git submodule update --init crates/neoc-vm-lute/lute"
				else `no tests folder in {root}`
		)
		process.exit(2)
	end

	local files: { string } = {}
	for _, dir in { "std", "lute", "batteries" } do
		walk(`{root}/tests/{dir}`, `{dir}/`, function(f)
			return endsWith(f, ".test.luau")
		end, files)
	end
	table.sort(files)
	local selected: { string } = {}
	for _, f in files do
		local all = true
		for _, x in filters do
			if not string.find(f, x, 1, true) then
				all = false
				break
			end
		end
		if all then
			table.insert(selected, f)
		end
	end
	if #selected == 0 then
		if #filters > 0 then
			local quoted = {}
			for _, f in filters do
				table.insert(quoted, quote(f))
			end
			eprint(`no test file under {root}/tests matches {table.concat(quoted, " and ")}`)
		else
			eprint(`no test files under {root}/tests/\{std,lute,batteries}`)
		end
		process.exit(2)
	end

	--- The expected gaps of the tests folder: for each file (as listed, `std/luau.test.luau`), the full names of the cases
	--- it is expected to fail and why. Lute's are in scripts/lute-tests.gaps.json; another root keeps its own in `gaps.json`.
	type Gap = { why: string, cases: { string } }
	local gapsPath = if root == lute then resolve(repo, "scripts/lute-tests.gaps.json") else resolve(root, "gaps.json")
	local gaps: { [string]: Gap } = if fs.exists(gapsPath) then json.deserialize(fs.readFileToString(gapsPath)) :: any else {}

	--- The driver (scripts/lute-tests.driver.luau, shared with the specification) for one file, with its path filled in,
	--- and the token that names its run (a trailing comment, so it changes nothing the driver does).
	local driverTemplate = fs.readFileToString(resolve(repo, "scripts/lute-tests.driver.luau"))
	local runId = string.format("%x%x%s", os.time(), math.floor((os.clock() % 1) * 1e9), string.match(tostring({}), "%x+$") or "")
	local function driver(file: string, token: string): string
		local name = string.gsub(file, "%.luau$", "")
		local text = string.gsub(driverTemplate, "@FILE@", function()
			return name
		end)
		return `{text}\n-- {token}\n`
	end

	type Result = {
		file: string,
		pass: boolean,
		--- Fails only cases its expected gap lists.
		gap: boolean,
		reason: string,
		exit: number?,
		timedOut: boolean,
		--- The cases the reporter listed as failed, in its order.
		failedCases: { string },
	}
	local results: { Result } = {}

	local function trim(line: string): string
		return string.match(line, "^%s*(.-)%s*$") :: string
	end

	--- The output's lines, trimmed, without the reporter's colours.
	local function plainLines(out: string): { string }
		local plain = string.gsub(out, "\27%[[%d;]*m", "")
		local lines = {}
		for line in string.gmatch(plain .. "\n", "([^\n]*)\n") do
			table.insert(lines, trim(line))
		end
		return lines
	end

	local CROSS = "❌"

	local function isHeading(line: string): boolean
		return string.match(line, "^Failed Tests %(%d+%):$") ~= nil
	end

	local function find(lines: { string }, from: number, test: (string) -> boolean): number?
		for n = from, #lines do
			if test(lines[n]) then
				return n
			end
		end
		return nil
	end

	local function clip(line: string): string
		local length = utf8.len(line)
		if length == nil then
			return if #line > 200 then string.sub(line, 1, 199) .. "…" else line
		end
		if length > 200 then
			return string.sub(line, 1, (utf8.offset(line, 200) :: number) - 1) .. "…"
		end
		return line
	end

	--- Why a file failed: the first failing case `reporter.simple` lists, with its diagnostic, else the first error.
	local function firstFailure(out: string): string
		local lines = plainLines(out)
		local heading = find(lines, 1, isHeading)
		local first = if heading then find(lines, heading + 1, function(l)
			return startsWith(l, CROSS)
		end) else nil
		if first then
			local name = string.gsub(lines[first], "^" .. CROSS .. "%s*", "")
			local detail = {}
			for n = first + 1, #lines do
				local l = lines[n]
				if l == "" or startsWith(l, CROSS) or l == "Stacktrace:" or string.match(l, "^%-+$") then
					break
				end
				table.insert(detail, l)
			end
			-- An assertion or hook prints its place, then what failed; a runtime error prints only its message.
			local where, what = detail[1], detail[2]
			local diagnostic = if what ~= nil and string.match(where, ":%d+$") then `{what} ({where})` else (where or "")
			return clip(if diagnostic ~= "" then `{name}: {diagnostic}` else name)
		end
		local counted = find(lines, 1, function(l)
			return string.match(l, "^Failed: [1-9]%d*") ~= nil
		end)
		if counted and not heading then
			return `{string.match(lines[counted], "^Failed: (%d+)")} case(s) failed and the reporter listed none (the runner could not record them)`
		end
		local text = {}
		for _, l in lines do
			if l ~= "" and not string.match(l, "^[=%-]+$") then
				table.insert(text, l)
			end
		end
		for _, l in text do
			local hit = string.find(l, "error") or string.find(l, "Error") or string.find(l, "failed") or string.find(l, "FAIL")
			if (hit or string.find(l, CROSS, 1, true)) and not startsWith(l, "stack traceback") then
				return clip(l)
			end
		end
		return clip(text[1] or "no output")
	end

	type Reported = { names: { string }?, listed: number?, total: number? }

	--- What `reporter.simple` reported: the full names it lists under `Failed Tests (n):`, the `n` it gives there, and the
	--- total of its `Failed: n` line (the last one, after the list), each nil when it is not there.
	local function reported(out: string): Reported
		local lines = plainLines(out)
		local heading = find(lines, 1, isHeading)
		local total: number? = nil
		for n = #lines, (heading or 0) + 1, -1 do
			local count = string.match(lines[n], "^Failed: (%d+)")
			if count then
				total = tonumber(count)
				break
			end
		end
		if not heading then
			return { total = total }
		end
		local listed = tonumber(string.match(lines[heading], "^Failed Tests %((%d+)%):$"))
		local names = {}
		for n = heading + 1, #lines do
			if startsWith(lines[n], CROSS) then
				table.insert(names, (string.gsub(lines[n], "^" .. CROSS .. "%s*", "")))
			end
		end
		return { names = names, listed = listed, total = total }
	end

	local function distinct(names: { string }): number
		local seen, n = {}, 0
		for _, name in names do
			if not seen[name] then
				seen[name] = true
				n += 1
			end
		end
		return n
	end

	--- The full names of the cases `reporter.simple` lists under `Failed Tests (n):`, or nil when it lists fewer than it
	--- counts, no list at all (a file that did not load, a run that was killed), or names fewer failures than its
	--- `Failed: n` total counts (a case and its `afterEach` hook failing name one case twice and count it once).
	local function failedCases(out: string): { string }?
		local r = reported(out)
		if r.names == nil or #r.names ~= r.listed or r.total ~= distinct(r.names) then
			return nil
		end
		return r.names
	end

	--- Why the reporter's failures cannot be trusted to be all of them, when its total and its list disagree.
	local function unreported(out: string): string?
		local r = reported(out)
		if r.names == nil or r.total == nil then
			return nil
		end
		local named = distinct(r.names)
		return if named == r.total
			then nil
			else `the reporter counts {r.total} failed but names {named}: {clip(table.concat(r.names, ", "))}`
	end

	local function contains(list: { string }, item: string): boolean
		return table.find(list, item) ~= nil
	end

	--- Sends `signal` (TERM or KILL) to the run whose command line holds `token`.
	local function signal(token: string, which: string)
		local argv = if windows
			then {
				"powershell",
				"-NoProfile",
				"-NonInteractive",
				"-Command",
				"Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -like '*"
					.. token
					.. "*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }",
			}
			else { "pkill", `-{which}`, "-f", token }
		pcall(process.run, argv, { stdio = "none" })
	end

	--- Waits until `done()` or `seconds` pass; whether it is done.
	local function within(done: () -> boolean, seconds: number): boolean
		local started = os.clock()
		while not done() do
			if os.clock() - started >= seconds then
				return false
			end
			task.wait(POLL)
		end
		return true
	end

	local runs = 0

	--- Runs one file. A file that outlives the timeout gets SIGTERM (neoc's graceful shutdown), then SIGKILL after a
	--- grace, and is given up on a grace after that, so nothing can hold the run past timeout + 2 x GRACE.
	local function run(file: string): Result
		runs += 1
		local token = `lute-tests-run-{runId}-{runs}`
		-- Lute has no permission model, so every `@lute/*` module is there for a script as it is under `lute test`; neoc
		-- asks its policy about each one by its `@lute/<module>` name, and `NEOC_ALLOW` grants them all, to this run and to
		-- every `neoc` a test starts (Lute's own tests run `process.execPath()` on files they write). No built-in `std:*` or
		-- `lib:*` module is named, but this is effectively full trust: `@lute/process` runs any program and reads and writes
		-- the environment, as `std:process` does (decision 031). `--no-prompt` keeps a run from waiting on a terminal.
		local outcome: { ok: boolean, value: any }? = nil
		local runner = task.spawn(function()
			local ok, value = pcall(process.run, { neoc, "run", "--no-prompt", "-e", driver(file, token) }, {
				cwd = root,
				env = { NEOC_ALLOW = LUTE_MODULES },
			})
			outcome = { ok = ok, value = value }
		end)
		local function finished(): boolean
			return outcome ~= nil
		end

		local timedOut = false
		if not within(finished, timeoutS) then
			timedOut = true
			signal(token, "TERM")
			if not within(finished, GRACE) then
				signal(token, "KILL")
				within(finished, GRACE)
			end
		end
		if not outcome then
			pcall(task.cancel, runner)
		end

		local code: number? = nil
		local text = ""
		if outcome and outcome.ok then
			local result = outcome.value
			code = if result.signal then nil else result.exitcode
			text = `{result.stdout}\n{result.stderr}`
		elseif outcome then
			text = tostring(outcome.value)
		end
		local pass = not timedOut and code == 0
		local failed = if pass or timedOut then nil else failedCases(text)
		local entry = gaps[file]
		local expected = if entry then entry.cases else {}
		local unexpected = {}
		for _, name in failed or {} do
			if not contains(expected, name) then
				table.insert(unexpected, name)
			end
		end
		local gap = not pass and code == 1 and failed ~= nil and #failed > 0 and #unexpected == 0
		local reason = ""
		if gap then
			reason = `fails only its expected gap ({(entry :: Gap).why}): {table.concat(failed :: { string }, ", ")}`
		elseif timedOut then
			reason = `timed out after {timeoutS}s`
		elseif not pass then
			reason = if #expected > 0 and #unexpected > 0
				then clip(`fails outside its expected gap: {table.concat(unexpected, ", ")}`)
				else unreported(text) or firstFailure(text)
		end
		return {
			file = file,
			pass = pass,
			gap = gap,
			reason = reason,
			exit = if timedOut then nil else code,
			timedOut = timedOut,
			failedCases = failed or {},
		}
	end

	--- The cases listed for `result`'s file that no longer fail: the gap list should lose them.
	local function stale(result: Result): { string }
		if not result.pass and not result.gap then
			return {}
		end
		local entry = gaps[result.file]
		local passed = {}
		for _, name in if entry then entry.cases else {} do
			if not contains(result.failedCases, name) then
				table.insert(passed, name)
			end
		end
		return passed
	end

	for _, file in selected do
		local result = run(file)
		table.insert(results, result)
		local label = if result.pass then "PASS" elseif result.gap then "GAP " else "FAIL"
		print(`{label}  {file}{if result.reason ~= "" then `  {result.reason}` else ""}`)
		local passed = stale(result)
		if #passed > 0 then
			print(`      stale gap: remove from {relative(repo, gapsPath)}, these now pass: {table.concat(passed, ", ")}`)
		end
	end

	local n = 0
	local withGap: { string } = {}
	local failing: { string } = {}
	for _, r in results do
		if r.pass then
			n += 1
		elseif r.gap then
			table.insert(withGap, r.file)
		else
			table.insert(failing, r.file)
		end
	end
	print(`\nPassing: {n} / {#selected}`)
	if #withGap > 0 then
		print(`Expected gaps: {#withGap} ({table.concat(withGap, ", ")}); every other case passes`)
	end
	if jsonPath then
		local entries = {}
		for _, r in results do
			table.insert(entries, {
				file = r.file,
				pass = r.pass,
				gap = r.gap,
				reason = r.reason,
				exit = if r.exit == nil then json.null else r.exit,
				timedOut = r.timedOut,
				failedCases = r.failedCases,
			})
		end
		local report = {
			neoc = relative(repo, neoc),
			root = relative(repo, root),
			passing = n,
			gaps = #withGap,
			total = #selected,
			results = entries,
		}
		fs.writeStringToFile(jsonPath, json.serialize(report, true) .. "\n")
	end
	if atLeast ~= nil then
		if n < atLeast then
			print(`Regression: {n} pass, fewer than the floor of {atLeast}`)
		elseif n > atLeast then
			print(`Above the floor of {atLeast}: raise scripts/lute-tests.floor to {n}`)
		end
		if #failing > 0 then
			local s = #failing == 1
			print(`Regression: {#failing} file{if s then "" else "s"} fail{if s then "s" else ""}: {table.concat(failing, ", ")}`)
		end
		process.exit(if n >= atLeast and #failing == 0 then 0 else 1)
	end
	process.exit(if n + #withGap == #selected then 0 else 1)
end

-- Lute v1.0.0 exits 0 when the main thread raises after it has yielded (neoc exits 1), and every file or process
-- call yields, so an error in the scoreboard could pass a gate: catch it and exit 1.
local ok, err = xpcall(main, debug.traceback)
if not ok then
	eprint(`scripts/lute-tests.luau failed: {err}`)
	process.exit(1)
end

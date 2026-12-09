-- Scoreboard for story 030: run Lute's own test files on neoc.
--
--   scripts/lute.sh run scripts/lute-tests.luau [--neoc path] [--root dir] [--dirs a,b] [--gaps file] [--json out.json] [--timeout seconds] [--at-least n] [--nonce token] [filter...]
--
-- Repository tooling is Luau (story 030, "Decisions made along the way"): this runs on the pinned Lute
-- (scripts/lute.sh, scripts/lute.ps1), which stays the runner for this gate because it judges neoc, and it runs
-- unchanged on neoc too (`neoc run --allow <the @lute modules> scripts/lute-tests.luau [args]`).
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
-- `--gaps file` names the expected-gaps list outright (instead of the root's `gaps.json`, else this repository's).
-- `--dirs std,batteries` narrows it to the named folders under <root>/tests (scripts/lute-paired.luau, story 037, runs the
-- scoreboard so over the std and batteries suites). Each file's case counts come from the reporter's own `Total:`,
-- `Passed:` and `Failed:` lines and are printed in a closing `Cases:` line and written to `--json` (`cases`, `casesPassed`,
-- `casesFailed`: null when the reporter never printed them, as for a file that did not load or was killed).
-- Expected gaps: a file may fail only the cases a decision leaves unbuilt (decision 032: `std/luau`'s
-- `LuauTypeofModuleSuite` typeofModule cases). They are listed by file and full case name in
-- scripts/lute-tests.gaps.json (a --root with a gaps.json of its own uses that instead). A file whose failed cases are all
-- listed for it is GAP, not FAIL; one that fails any other case, or fails without the reporter naming every failure
-- its `Failed: n` total counts, is FAIL; a listed case that passes is reported as a stale gap to remove from the list.
-- Exit status: 0 when every selected file passes or is GAP, 1 when one fails, 2 when the command is used wrongly. With
-- `--at-least n` (CI passes the floor in scripts/lute-tests.floor), 0 when at least n pass and none fails, 1 when fewer
-- pass or any file fails (a GAP that turns FAIL included): a regression from the recorded count fails, and more
-- passing is welcome (raise the floor with it).
-- A file that outlives `--timeout` gets SIGTERM (neoc's graceful shutdown), then SIGKILL after a grace, and is given up
-- on a grace after that, once no process is seen to carry its run's token (looked for up to one grace more, each lookup
-- given whatever is left of it, so a survivor seen late can still be seen to go), so nothing
-- holds the run past timeout + 3 x GRACE. Lute v1.0.0's `process.run` returns no process id, cannot kill, and leaves the
-- child running when the task waiting on it is cancelled, so each run's driver carries a unique token in a trailing
-- comment, the signal is sent to the process whose command line holds it (`pkill -f` on Unix, `Stop-Process` through
-- PowerShell on Windows), and the run is then looked for the same way (`pgrep -f`, CIM). Each signal and each lookup
-- has a deadline of its own inside the grace it belongs to (Lute's `process.run` has no timeout, so each runs on a task
-- this one watches), so a lookup that stalls cannot hold the scoreboard past that bound. A run that cannot be seen to
-- have gone (still there, a lookup that fails or does not answer in time) is reported on stderr with what the kill
-- said (a `pkill` that exits 1 and printed something included: Linux's does when it could not signal what it matched),
-- and the scoreboard stops there and exits 1.
-- Lute v1.0.0 cannot write to stderr either, so the few messages that go there are written by a child shell.
-- Its own acceptance check is scripts/lute-tests.check.luau, over the fixtures in scripts/lute-tests.fixtures.

local fs = require("@std/fs")
local json = require("@std/json")
local path = require("@std/path")
local process = require("@lute/process")
local system = require("@lute/system")
local task = require("@lute/task")
local tooling = require("./tooling")

local windows = string.lower(system.os) == "windows_nt"

--- Forward slashes, as the scoreboard prints paths on every platform.
local function slashes(p: string): string
	return (string.gsub(p, "\\", "/"))
end

local function resolve(...: string): string
	-- Lute's path module reads a UNC (`//server/share`) or extended (`//?/F:`) path as relative to the working folder, so
	-- such a path keeps its own spelling: its parts are joined and normalized as text, never re-parsed by the module
	if windows and string.sub(tooling.slashes(select(1, ...)), 1, 2) == "//" then
		return tooling.normalize(table.concat({ ... }, "/"))
	end
	return path.format(path.resolve(...))
end

--- `to` relative to `from`, or `to` itself (absolute) when there is no relative path between them: `@std/path`
--- raises for paths on different Windows drives.
local function relative(from: string, to: string): string
	local ok, rel = pcall(function()
		return path.format(path.relative(from, to))
	end)
	return slashes(if ok then rel else to)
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
		"usage: scripts/lute.sh run scripts/lute-tests.luau [--neoc path] [--root dir] [--dirs a,b] [--gaps file] [--json out.json] [--timeout seconds] [--at-least n] [--nonce token] [filter...]"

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
	local dirs: { string } = { "std", "lute", "batteries" }
	local gapsOverride: string? = nil
	local jsonPath: string? = nil
	local timeoutS = 30
	local atLeast: number? = nil
	local nonce: string? = nil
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
		elseif arg == "--dirs" then
			local value = operand()
			local names = tooling.split(value, ",")
			for _, name in names do
				if not string.match(name, "^[%w_-]+$") then
					usage(`--dirs needs folder names under tests/ separated by commas, not {quote(value)}`)
				end
			end
			dirs = names
		elseif arg == "--gaps" then
			gapsOverride = resolve(operand())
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
		elseif arg == "--nonce" then
			local value = operand()
			if not string.match(value, "^[%w_-]+$") then
				usage(`--nonce needs a token of letters, digits, - and _, not {quote(value)}`)
			end
			nonce = value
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
	for _, dir in dirs do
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
			eprint(`no test files under {root}/tests/\{{table.concat(dirs, ",")}}`)
		end
		process.exit(2)
	end

	--- The expected gaps of the tests folder: for each file (as listed, `std/luau.test.luau`), the full names of the cases
	--- it is expected to fail and why. Lute's are in scripts/lute-tests.gaps.json; a root may keep its own in `gaps.json`.
	type Gap = { why: string, cases: { string } }
	-- (a root's own `gaps.json` when it has one; else this repository's, so a clean checkout of the same pin as the
	-- default one gets the same exceptions, and scripts/lute-paired.luau judges both runtimes by one list)
	-- `--gaps <file>` names the list outright (scripts/lute-paired.luau passes the one it judges by, so a root cannot shadow it)
	local gapsPath = gapsOverride
		or (if fs.exists(resolve(root, "gaps.json")) then resolve(root, "gaps.json") else resolve(repo, "scripts/lute-tests.gaps.json"))
	if gapsOverride and not fs.exists(gapsOverride) then
		usage(`--gaps file not found: {gapsOverride}`)
	end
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

	type Counts = { total: number, passed: number, failed: number }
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
		--- Why a run that timed out may still be running: it could not be seen to end.
		stuck: string?,
		--- The token the run's command line holds.
		token: string,
		--- The reporter's own totals (`Total:`, `Passed:`, `Failed:`); nil when it never printed them.
		counts: Counts?,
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

	--- The totals `reporter.simple` prints at the end of a run (`Total:  n`, `Passed: n ✓`, `Failed: n ✗`), the last of each,
	--- or nil unless all three are there and add up (`Passed + Failed = Total`: a case neither passed nor failed was
	--- skipped or lost, and no count may hide it).
	local function counts(out: string): Counts?
		local total, passed, failed
		for _, line in plainLines(out) do
			total = tonumber(string.match(line, "^Total:%s+(%d+)$")) or total
			passed = tonumber(string.match(line, "^Passed:%s+(%d+)")) or passed
			failed = tonumber(string.match(line, "^Failed:%s+(%d+)")) or failed
		end
		if total == nil or passed == nil or failed == nil or passed + failed ~= total then
			return nil
		end
		return { total = total, passed = passed, failed = failed }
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

	--- Waits until `done()` or `seconds` pass, looking every `every` seconds (POLL by default); whether it is done.
	local function within(done: () -> boolean, seconds: number, every: number?): boolean
		local started = os.clock()
		while not done() do
			if os.clock() - started >= seconds then
				return false
			end
			task.wait(every or POLL)
		end
		return true
	end

	--- A helper command's exit code and output, or why it did not run to an exit (`code` is nil then; `expired` is
	--- true when it did not answer in time).
	type Ran = { code: number?, out: string, why: string?, expired: boolean? }

	--- Runs a helper command (one that finds or signals a run), giving it `seconds` to answer; never raises. Lute's
	--- `process.run` has no timeout, so the command runs on a task of its own that this one watches: a lookup that stalls
	--- (a hung CIM provider, a process table that will not be read) is given up on at the deadline and reported as not
	--- answering, so the scoreboard's own deadlines hold. Lute does not end a child when its task is cancelled, so a
	--- stalled command may linger; it only reads or signals, and the scoreboard says it could not tell, and fails.
	local function command(argv: { string }, env: { [string]: string }?, seconds: number): Ran
		local outcome: { ok: boolean, value: any }? = nil
		local helper = task.spawn(function()
			local ok, value = pcall(process.run, argv, { env = env })
			outcome = { ok = ok, value = value }
		end)
		local answered = within(function()
			return outcome ~= nil
		end, seconds)
		if not answered then
			pcall(task.cancel, helper)
			return { out = "", why = `{argv[1]} did not answer within {math.ceil(seconds * 10) / 10}s`, expired = true }
		end
		local done = outcome :: { ok: boolean, value: any }
		if not done.ok then
			return { out = "", why = `{argv[1]} could not be started: {tostring(done.value)}` }
		end
		local result = done.value
		local out = trim(`{result.stdout}\n{result.stderr}`)
		if result.signal then
			return { out = out, why = `{argv[1]} was ended by {result.signal}` }
		end
		return { code = result.exitcode, out = out }
	end

	-- On Windows, PowerShell finds a run by its command line through CIM. The token is handed over in the environment,
	-- not on PowerShell's own command line, so PowerShell never finds itself. Each script exits as `pkill` and `pgrep`
	-- do: the kill 0 when every process it found was stopped (or had already gone), 3 when one could not be; the probe
	-- 0 when a process still carries the token (printing its ids), 1 when none does, 2 when it cannot tell.
	local FIND_RUN = "@(Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -and $_.CommandLine.Contains($env:LUTE_TESTS_TOKEN) })"
	local WINDOWS_KILL = "$ErrorActionPreference = 'Stop'; try { $failed = 0; foreach ($p in "
		.. FIND_RUN
		.. ") { try { Stop-Process -Id $p.ProcessId -Force } catch { if (Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue) { [Console]::Error.WriteLine($_.Exception.Message); $failed = 1 } } }; if ($failed) { exit 3 } else { exit 0 } } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 3 }"
	local WINDOWS_PROBE = "$ErrorActionPreference = 'Stop'; try { $found = "
		.. FIND_RUN
		.. "; if ($found.Count -gt 0) { ($found | ForEach-Object { $_.ProcessId }) -join ' '; exit 0 } else { exit 1 } } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 2 }"

	local function powershell(script: string, token: string, seconds: number): Ran
		return command(
			{ "powershell", "-NoProfile", "-NonInteractive", "-Command", script },
			{ LUTE_TESTS_TOKEN = token },
			seconds
		)
	end

	--- Sends `which` (TERM or KILL; on Windows both stop the process) to the run whose command line holds `token`,
	--- waiting up to `seconds` for the answer. Nil when it was sent or no such process is left, else why it could not be
	--- sent (what the tool printed included).
	local function signal(token: string, which: string, seconds: number): string?
		local tool = if windows then "Stop-Process" else `pkill -{which}`
		local r = if windows
			then powershell(WINDOWS_KILL, token, seconds)
			else command({ "pkill", `-{which}`, "-f", token }, nil, seconds)
		if r.why then
			return `{tool}: {r.why}`
		end
		-- 0: signalled. 1: no process matched, so the run has gone, and that is all Windows's script means by it; but
		-- Linux's `pkill` also exits 1 when it matched processes it could not signal, and says so on stderr, so an exit 1
		-- that printed something keeps what it said. Anything else is an error.
		if r.code == 0 or (r.code == 1 and r.out == "") then
			return nil
		end
		return `{tool} exited {r.code}{if r.out ~= "" then `: {r.out}` else ""}`
	end

	--- Whether a process still carries `token` (true, with the ids found), none does (false), or that cannot be told
	--- (nil, with why, and whether the lookup did not answer within `seconds`).
	local function running(token: string, seconds: number): (boolean?, string, boolean)
		local tool = if windows then "Get-CimInstance" else "pgrep -f"
		local r = if windows then powershell(WINDOWS_PROBE, token, seconds) else command({ "pgrep", "-f", token }, nil, seconds)
		if r.why then
			return nil, `{tool}: {r.why}`, r.expired == true
		elseif r.code == 0 then
			return true, `process {string.gsub(r.out, "%s+", ", ")}`, false
		elseif r.code == 1 then
			return false, "", false
		end
		return nil, `{tool} exited {r.code}{if r.out ~= "" then `: {r.out}` else ""}`, false
	end

	--- Ends the run named by `token`, which outlived its timeout: SIGTERM (neoc's graceful shutdown), SIGKILL after a
	--- grace, given up on a grace after that; then waits up to a grace more for no process to carry the token. Every
	--- signal and every lookup has its own deadline inside the grace it belongs to, so a stalled one (a hung CIM
	--- provider) costs no more than that grace, and a lookup that does not answer counts as not knowing, which fails
	--- loudly as a survivor does. Nil when the run is seen to be gone, else what is known about why it may still be
	--- running. Lute's `process.run` does not end the child when the task waiting on it is cancelled, so a run is never
	--- given up on until this says it is gone.
	local function stop(token: string, finished: () -> boolean): string?
		local problems: { string } = {}
		--- Sends `which` and then waits for the run to finish, all within one grace.
		local function send(which: string)
			local deadline = os.clock() + GRACE
			local why = signal(token, which, GRACE)
			if why then
				table.insert(problems, why)
			end
			return within(finished, math.max(deadline - os.clock(), 0))
		end
		if not send("TERM") then
			send("KILL")
		end
		local state: boolean?, detail = true, ""
		local answered = false
		-- Why the latest lookup did not answer, when it did not after an earlier one had.
		local stalled: string? = nil
		local deadline = os.clock() + GRACE
		while true do
			-- Each lookup gets whatever is left of the grace, however much that is: a survivor seen a moment ago may have
			-- gone since, and a late lookup that answers is worth more than the earlier observation. Less than one poll
			-- left is no time to ask in, and the last answer stands.
			local left = deadline - os.clock()
			if left <= POLL then
				break
			end
			local seen: boolean?, why: string, expired: boolean = running(token, left)
			if expired and answered then
				-- A late lookup that did not answer does not take back what an earlier one said; both are reported.
				stalled = why
				break
			end
			state, detail = seen, why
			answered = answered or not expired
			-- A lookup that did not answer is not asked again: another would stall the same way.
			if state == false or expired then
				break
			end
			-- Wait before asking again, but never so long that no lookup could follow: at most half of what is left, so
			-- a survivor seen with less than one pause of the grace left still gets a final lookup.
			task.wait(math.max(math.min(0.1, (deadline - os.clock()) / 2), 0))
		end
		if state == false then
			return nil
		end
		if state then
			table.insert(problems, 1, `{detail} still carries it`)
			if stalled then
				table.insert(problems, 2, `the latest lookup did not answer in time ({stalled})`)
			end
		else
			table.insert(problems, 1, `whether it still runs cannot be told ({detail})`)
		end
		return table.concat(problems, "; ")
	end

	local runs = 0

	--- Runs one file. A file that outlives the timeout gets SIGTERM (neoc's graceful shutdown), then SIGKILL after a
	--- grace, and is given up on a grace after that, so nothing can hold the run past timeout + 2 x GRACE.
	local function run(file: string): Result
		runs += 1
		local token = `lute-tests-run-{runId}-{runs}`
		-- Lute has no permission model, so every `@lute/*` module is there for a script as it is under `lute test`; neoc
		-- asks its policy about each one by its `@lute/<module>` name, and `NEOC_ALLOW` grants them all, to this run and to
		-- every `neoc` a test starts (Lute's own tests run `process.execPath()` on files they write). No built-in `@neoc/*`
		-- module is named, but this is effectively full trust: `@lute/process` runs any program and reads and writes
		-- the environment, as `@neoc/process` does (decision 031). `--no-prompt` keeps a run from waiting on a terminal.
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
		local stuck: string? = nil
		if not within(finished, timeoutS) then
			timedOut = true
			stuck = stop(token, finished)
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
			stuck = stuck,
			token = token,
			counts = if timedOut then nil else counts(text),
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
		if result.stuck then
			-- A run left behind can hold files, ports or the machine and change what the next file sees: stop here.
			local how = if windows
				then "Stop-Process on the process whose command line holds that token"
				else `pkill -KILL -f {result.token}`
			eprint(
				`scripts/lute-tests.luau: could not stop {file} after it timed out: {result.stuck}. Its command line holds the token {result.token}; stop it by hand ({how}). The scoreboard stops here and fails.`
			)
			process.exit(1)
		end
	end

	--- The completion record, when the caller gave a nonce (scripts/lute.sh does): the last line of a run that reached its
	--- verdict. A defensive check: Lute has been shown to end a run early with status 0
	--- (.issues/lute/a-child-vm-call-can-end-the-run-early.md), so the launcher trusts a run only when it ends with its
	--- own nonce.
	local function finish(code: number)
		if nonce ~= nil then
			print(`lute-gate: done {nonce}`)
		end
		process.exit(code)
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
	local caseTotal, casePassed, caseFailed, uncounted = 0, 0, 0, 0
	for _, r in results do
		if r.counts then
			caseTotal += r.counts.total
			casePassed += r.counts.passed
			caseFailed += r.counts.failed
		else
			uncounted += 1
		end
	end
	print(`\nPassing: {n} / {#selected}`)
	print(
		`Cases: {casePassed} passed, {caseFailed} failed of {caseTotal}{if uncounted > 0 then ` ({uncounted} file{if uncounted == 1 then "" else "s"} without counts)` else ""}`
	)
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
				cases = if r.counts then r.counts.total else json.null,
				casesPassed = if r.counts then r.counts.passed else json.null,
				casesFailed = if r.counts then r.counts.failed else json.null,
			})
		end
		local report = {
			neoc = relative(repo, neoc),
			root = relative(repo, root),
			passing = n,
			gaps = #withGap,
			total = #selected,
			cases = caseTotal,
			casesPassed = casePassed,
			casesFailed = caseFailed,
			filesWithoutCounts = uncounted,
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
		finish(if n >= atLeast and #failing == 0 then 0 else 1)
	end
	finish(if n + #withGap == #selected then 0 else 1)
end

-- Lute v1.0.0 exits 0 when the main thread raises after it has yielded (neoc exits 1), and every file or process
-- call yields, so an error in the scoreboard could pass a gate: catch it and exit 1.
local ok, err = xpcall(main, debug.traceback)
if not ok then
	eprint(`scripts/lute-tests.luau failed: {err}`)
	process.exit(1)
end

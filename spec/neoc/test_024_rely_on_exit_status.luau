--!nocheck
-- Story 024: Rely on the exit status and a clean shutdown.

local proc = require("../harness/proc")
local target = require("../harness/target")

local STORY = { "neoc", "024" }

local STARTS_A_PROCESS = [[local process = require("@neoc/process")
local child = assert(process.spawn({ program = "sh", args = { "-c", "sleep 300 & echo $$ $!; wait" } }))
local ids = ""
while not string.find(ids, "\n", 1, true) do ids = ids .. assert(child:read()) end
print("ids " .. ids)
kept = child  -- a global of the script (`_G` is the built-ins, read-only as in Lute)
]]

local OBSERVER = [[#!/bin/sh
neoc "$@" > child-output
result=$?
cat child-output
sed -n '/^ids /p' child-output > child-ids
read -r label child grandchild < child-ids
[ "$label" = ids ] && [ -n "$child" ] && [ -n "$grandchild" ] || exit 125
for pid in "$child" "$grandchild"; do
    tries=0
    while [ -r "/proc/$pid/stat" ]; do
        read -r stat < "/proc/$pid/stat" || break
        case "${stat##*) }" in Z*|X*) break ;; esac
        tries=$((tries + 1))
        if [ "$tries" -ge 200 ]; then echo "live PID $pid after neoc exit" >&2; exit 125; fi
        sleep 0.05
    done
done
exit "$result"
]]

local function alive(pid: number): boolean
	local out = proc.run({ "ps", "-o", "stat=", "-p", tostring(pid) }).stdout
	out = string.gsub(out, "^%s+", "")
	out = string.gsub(out, "%s+$", "")
	return out ~= "" and string.sub(out, 1, 1) ~= "Z"
end

--- Start `neoc run --allow @neoc/workers,@neoc/time,@neoc/fs <name>` in the background, output to files.
local function start(sandbox: any, t: any, source: string)
	sandbox:write("main.luau", source)
	local bg = proc.spawn(
		{ sandbox.neoc_bin, "run", "--allow", "@neoc/workers,@neoc/time,@neoc/fs", "main.luau" },
		{ cwd = sandbox.work, env = sandbox:env() }
	)
	t:cleanup(function()
		if proc.alive(bg) then
			proc.signal(bg, "KILL")
		end
	end)
	return bg
end

local function output(bg: any): string
	return proc.stdout(bg) .. proc.stderr(bg)
end

--- The script writes ready.txt when it is up (its stdout is block-buffered into a file, so it is no signal).
local function waitReady(sandbox: any, bg: any, timeout: number?)
	local up = proc.until_(function()
		return sandbox:exists("ready.txt") or not proc.alive(bg)
	end, timeout or 20, 0.1)
	if not (up and sandbox:exists("ready.txt")) then
		proc.signal(bg, "KILL")
		error(`the script never got ready: {output(bg)}`, 0)
	end
end

return function(spec)
	-- A run that succeeds exits 0.
	spec.test("a successful run exits 0", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		spec.eq(sandbox:script('print("fine")').code, 0)
		spec.eq(sandbox:eval("local x = 1").code, 0)
	end)

	-- Every failure of a run exits 1: a script error, a refused module, an invalid `neoc.json`, an unknown module name, an
	-- unreadable package, a failed test, a failed background task started with `@neoc/task`.
	spec.test("every failure of a run exits 1", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("raises.luau", 'error("boom")')
		sandbox:write("refused.luau", 'require("@neoc/fs")')
		sandbox:write("fine.luau", "print(1)")
		sandbox:write("bg.luau", 'local task = require("@neoc/task")\ntask.spawn(function() error("bg fail") end)\nprint("main done")')
		sandbox:write("failing.test.lua", 'local t = require("@neoc/test")\nt.test("x", function() t.expect(1):toBe(2) end)')
		sandbox:write("bad.zip", "not a zip")
		local cases = {
			{ "script error", { "run", "raises.luau" } },
			{ "refused module", { "run", "refused.luau" } },
			{ "unknown module name", { "run", "--allow", "@neoc/nope", "fine.luau" } },
			{ "unreadable package", { "run", "bad.zip" } },
			{ "failed test", { "run", "--allow", "@neoc/test", "failing.test.lua" } },
			{ "background task", { "run", "--allow", "@neoc/task", "bg.luau" } },
			{ "missing script", { "run", "nothere.luau" } },
		}
		for _, c in cases do
			local res = sandbox:neoc(c[2])
			spec.ok(res.code == 1, c[1] .. "\n" .. tostring(res))
		end
		sandbox:write("neoc.json", "{ bad")
		spec.eq(sandbox:run({ "fine.luau" }).code, 1) -- an invalid neoc.json
	end)

	-- A mistake in the command line (an unknown subcommand or flag, a removed flag) exits 2. (`-e` with a path is no longer a
	-- mistake: the path is the snippet's argument, decision 037.)
	local mistakes = {
		{ "unknown-subcommand", { "bogus" } },
		{ "unknown-flag", { "run", "--nope", "x.luau" } },
		{ "removed-flag-lua", { "run", "--lua", "x.luau" } },
		{ "removed-build", { "build", "x.luau" } },
		{ "removed-check", { "check", "x.luau" } },
		{ "removed-fmt", { "fmt" } },
		{ "removed-lsp", { "lsp" } },
		{ "removed-flag-neoc", { "run", "--neoc", "x.luau" } },
		{ "no-paths", { "run" } },
	}
	for _, c in mistakes do
		spec.test(`a mistake in the command line exits 2 [{c[1]}]`, { story = STORY, ac = 4 }, function(t)
			local sandbox = t.sandbox()
			sandbox:write("x.luau", 'print("never")')
			local res = sandbox:neoc(c[2])
			spec.ok(res.code == 2 and not spec.contains(res.stdout, "never"), res)
		end)
	end

	-- A test that hangs past its limit exits 124.
	spec.test("a test that hangs past its limit exits 124", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("hang.test.lua", 'local t = require("@neoc/test")\nt.test("spins", function() while true do end end)')
		local res = sandbox:run({ "--allow", "@neoc/test", "hang.test.lua" }, { env = { NEOC_TEST_TIMEOUT_SECS = "1" } })
		spec.eq(res.code, 124, res)
	end)

	-- A process the script started with `@neoc/process` does not outlive the run, however the run ends (success, error,
	-- failed test, timeout).
	local endings = {
		{ "success", "ends", "", 0 },
		{ "error", "raises", 'error("boom")', 1 },
		{ "failed-test", "fails.test", 'local t = require("@neoc/test")\nt.test("fails", function() t.expect(1):toBe(2) end)', 1 },
		{ "timeout", "hangs.test", 'local t = require("@neoc/test")\nt.test("spins", function() while true do end end)', 124 },
	}
	for _, c in endings do
		local id, name, ending, code = c[1], c[2], c[3], c[4]
		spec.test(`a process the script started does not outlive the run [{id}]`, { story = STORY, ac = 6 }, function(t)
			if proc.windows then
				t:skip("process ids and ps")
			end
			local sandbox = t.sandbox()
			sandbox:write(name .. ".lua", STARTS_A_PROCESS .. ending .. "\n")
			local args = { "run", "--allow", "@neoc/process,@neoc/test", name .. ".lua" }
			local env = { NEOC_TEST_TIMEOUT_SECS = "1" }
			if target.isDocker() then
				-- Keep the container alive after neoc exits and inspect the child IDs in their own PID namespace. The same
				-- integers on the host are unrelated.
				local observer = sandbox:write("observe.sh", OBSERVER, "755")
				local observed = sandbox:neoc(args, { env = env, exe = observer })
				spec.eq(observed.code, code, observed)
				return
			end
			local res = sandbox:neoc(args, { env = env })
			spec.eq(res.code, code, res)
			local line = nil
			for _, l in spec.lines(res.stdout) do
				if spec.startswith(l, "ids ") then
					line = l
					break
				end
			end
			spec.ok(line ~= nil, res)
			local pids = {}
			for w in string.gmatch(string.sub(line, 5), "%S+") do
				table.insert(pids, tonumber(w))
			end
			spec.eq(#pids, 2)
			local gone = proc.until_(function()
				for _, p in pids do
					if alive(p) then
						return false
					end
				end
				return true
			end, 10, 0.05)
			spec.ok(gone, "a process outlived the run: " .. table.concat(pids, " "))
		end)
	end

	-- Ctrl-C and SIGTERM do not kill the run outright: they tell the script to shut down (what `@neoc/workers` offers as
	-- `on_shutdown`), and the run ends when the script and its background work have.
	for _, sig in { { "sigterm", "TERM" }, { "ctrl-c", "INT" } } do
		spec.test(`a signal tells the script to shut down and the run ends when it has [{sig[1]}]`, { story = STORY, ac = 7 }, function(t)
			local sandbox = t.sandbox()
			local bg = start(
				sandbox,
				t,
				'local w = require("@neoc/workers")\nrequire("@neoc/fs").write("ready.txt", "1")\nw.on_shutdown():wait()\nprint("shutting down cleanly")'
			)
			waitReady(sandbox, bg)
			proc.signal(bg, sig[2])
			local code = proc.wait(bg, 20)
			local out = output(bg)
			spec.ok(code ~= nil, "the run did not end after the signal\n" .. out)
			spec.ok(code == 0, `rc={code}\n{out}`) -- not killed by the signal: it ended by itself
			spec.has(out, "shutting down cleanly")
		end)
	end

	-- ...any other run ends there, with status 130 (SIGINT): a script that ignores the shutdown signal still ends when it is
	-- sent Ctrl-C, as Lute's does (open question 21, settled).
	spec.test("a script that never waits for the signal is still interrupted", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		local bg = start(
			sandbox,
			t,
			'local time = require("@neoc/time")\nrequire("@neoc/fs").write("ready.txt", "1")\nwhile true do time.sleep(time.Duration.from_millis(50)) end'
		)
		waitReady(sandbox, bg)
		proc.signal(bg, "INT")
		local code = proc.wait(bg, 5)
		if code == nil then
			proc.signal(bg, "KILL")
			proc.wait(bg, 5)
			spec.fail("the run did not end after Ctrl-C")
		end
		-- neoc ended the run itself, with the status of the signal
		spec.ok(code == 130, `rc={code}\n{output(bg)}`)
	end)
end

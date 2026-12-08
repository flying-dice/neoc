--!nocheck
-- Story 023: Run test files and read the verdict.

local STORY = { "neoc", "023" }

local GOOD = 'local t = require("@neoc/test")\n'
	.. 't.test("one", function() t.expect(1):toBe(1) end)\n'
	.. 't.test("two", function() t.expect(2):toBe(2) end)'
local BAD = 'local t = require("@neoc/test")\n'
	.. 't.test("fine", function() t.expect(1):toBe(1) end)\n'
	.. 't.test("broken", function() t.expect(1):toBe(2) end)'
local SLOW = 'local t = require("@neoc/test")\nlocal time = require("@neoc/time")\n'
	.. 't.test("slowpoke", function() time.sleep(time.Duration.from_secs(30)) end)'

local ESC = string.char(27)

--- Drop the colour codes (`ESC [ digits ; ... m`).
local function plain(text: string): string
	return (string.gsub(text, ESC .. "%[[0-9;]*m", ""))
end

local function lastLine(text: string): string
	local lines = {}
	for line in string.gmatch(text, "[^\r\n]+") do
		table.insert(lines, line)
	end
	return lines[#lines] or ""
end

return function(spec)
	-- A file named `*.test.lua` or `*.spec.lua` that uses `@neoc/test` ends with `N passed` (green) ...
	spec.test("a green test file ends with n passed and exits 0", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		for _, name in { "g.test.lua", "g.spec.lua" } do
			sandbox:write(name, GOOD)
			local res = sandbox:run({ "--allow", "@neoc/test", name })
			spec.eq(res.code, 0, res)
			spec.eq(lastLine(plain(res.stdout)), "2 passed", res)
		end
	end)

	-- ...or `N passed, M failed` (red), and the process exits 1 when any test failed.
	spec.test("a red test file ends with n passed m failed and exits 1", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("b.test.lua", BAD)
		local res = sandbox:run({ "--allow", "@neoc/test", "b.test.lua" })
		spec.eq(res.code, 1, res)
		spec.eq(lastLine(plain(res.stdout)), "1 passed, 1 failed", res)
		spec.has(res.stdout, "broken") -- the failing test is named
	end)

	-- A test that does not end within 60 seconds (`NEOC_TEST_TIMEOUT_SECS` changes the limit) is reported by name as
	-- `timed out after <n>s` and the process exits 124.
	spec.test("a test that does not end is reported as timed out and exits 124", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("s.test.lua", SLOW)
		local res = sandbox:run({ "--allow", "@neoc/test,@neoc/time", "s.test.lua" }, { env = { NEOC_TEST_TIMEOUT_SECS = "1" } })
		spec.eq(res.code, 124, res)
		local out = plain(res.stdout)
		spec.ok(spec.contains(out, "slowpoke") and spec.contains(out, "timed out after 1s"), res)
	end)

	-- A file with any other name is run but not summarised, and a failing test in it does not fail the run.
	spec.test("a file with any other name is run but not summarised and does not fail the run", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("checks.lua", BAD)
		local res = sandbox:run({ "--allow", "@neoc/test", "checks.lua" })
		spec.eq(res.code, 0, res)
		local out = plain(res.stdout)
		spec.has(out, "broken") -- it ran
		spec.ok(not spec.contains(out, "passed") and not spec.contains(out, "failed")) -- no summary
	end)

	-- The test file needs `@neoc/test` allowed, like any module; the `luau-lib` template allows it in its `neoc.json`.
	spec.test("the test file needs lib test allowed and the luau-lib template allows it", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("g.test.lua", GOOD)
		local res = sandbox:run({ "g.test.lua" })
		spec.ok(res.code == 1 and spec.contains(res.output, 'permission denied for module "@neoc/test"'), res)
		spec.eq(sandbox:neoc({ "init", "lib", "--kind", "luau-lib" }).code, 0)
		local ok = sandbox:run({ "lib.test.lua" }, { cwd = sandbox.work .. "/lib" })
		spec.ok(ok.code == 0 and spec.contains(plain(ok.stdout), "passed"), ok)
	end)

	-- The summary uses colour codes whether or not the output is a terminal.
	spec.test("the summary uses colour codes whether or not the output is a terminal", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("g.test.lua", GOOD)
		sandbox:write("b.test.lua", BAD)
		local green = sandbox:run({ "--allow", "@neoc/test", "g.test.lua" }) -- stdout is a pipe here
		local red = sandbox:run({ "--allow", "@neoc/test", "b.test.lua" })
		spec.has(green.stdout, ESC .. "[32m2 passed" .. ESC .. "[0m")
		spec.has(red.stdout, ESC .. "[31m1 passed, 1 failed" .. ESC .. "[0m")
	end)
end

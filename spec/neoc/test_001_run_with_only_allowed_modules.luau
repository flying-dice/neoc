--!nocheck
-- Story 001: Run a script with only the modules it was allowed.
--
-- The scenarios are crates/neoc/features/001-run-with-only-allowed-modules.feature. Only what needs a terminal stays
-- here, until the features have a pseudo-terminal step.

local runner = require("../harness/runner")

local STORY = { "neoc", "001" }

return function(spec)
	spec.test("a script with no require never stops to ask at a terminal", { story = STORY, ac = 1, tags = { "pty" } }, function(t)
		local sandbox = t.sandbox()
		-- A script that uses only Luau and no `require` runs with no prompt, also at a terminal.
		sandbox:write("main.luau", "local t = {} for i = 1, 3 do t[#t + 1] = i * 2 end print(table.concat(t, \",\"))")
		local r = sandbox:tty({ "run", "main.luau" })
		spec.hasnt(r.text, runner.PROMPT_END, r)
		spec.has(r.text, "2,4,6", r)
		spec.eq(r.status, 0, r)
	end)
end

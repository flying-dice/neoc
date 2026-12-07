local ps = require("@std/process")
local test = require("@std/test")
local runner = require("@std/test/runner")
local reporter = require("@std/test/reporter")
local ok, err = pcall(require, "./tests/@FILE@")
if not ok then
	print("Error loading tests/@FILE@.luau: " .. tostring(err))
	ps.exit(1)
end
local result = runner.run(test._registered())
reporter.simple(result)
ps.exit(if result.failed ~= 0 then 1 else 0)

-- The driver that runs ONE of Lute's test files on neoc, the way `lute test` does (scripts/lute-tests.luau lists how it
-- differs). It is the single source of truth: the scoreboard (scripts/lute-tests.luau) and the specification
-- (crates/neoc/features/030-run-my-lute-project-unchanged.feature, run by crates/neoc/tests/features.rs) both read this
-- file, replace @FILE@ with the test file's path under tests/ (without `.luau`) and run it with
-- `neoc run --no-prompt -e <driver>` from the Lute checkout. The code comes first because `-e` takes the text as an
-- argument and a text that begins with `--` reads as an option. (The scoreboard appends one comment line naming the
-- run, so it can signal a run that outlives its timeout.)

--!nonstrict
-- A minimal unittest for the ported benchmark tests: `test(name, body)` registers a case, the `assert*` helpers
-- mirror unittest's, and `run()` runs every case in order and prints what `python -m unittest` prints at the end
-- ("Ran N tests", "OK" or "FAILED (failures=n)"), exiting 1 on a failure.
--
--   local t = require("../../lib/unittest")
--   t.test("what it does", function() t.assertEqual(f(1), 2) end)
--   t.run()

local pylib = require("./pylib")
local process = require("@lute/process")

local unittest = {}

local cases = {}

function unittest.test(name: string, body: () -> ())
	table.insert(cases, { name = name, body = body })
end

local function show(v): string
	if type(v) == "table" then
		local ok, text = pcall(pylib.dumps, v, { sortKeys = true })
		return if ok then text else tostring(v)
	end
	return if type(v) == "string" then string.format("%q", v) else tostring(v)
end

function unittest.fail(message: string)
	error({ assertion = message }, 0)
end

function unittest.assertEqual(actual, expected, message: string?)
	if not pylib.equal(actual, expected) then
		unittest.fail(`{show(actual)} != {show(expected)}` .. (if message then ` : {message}` else ""))
	end
end

function unittest.assertNotEqual(actual, expected, message: string?)
	if pylib.equal(actual, expected) then
		unittest.fail(`{show(actual)} == {show(expected)}` .. (if message then ` : {message}` else ""))
	end
end

function unittest.assertTrue(value, message: string?)
	if not value then
		unittest.fail(`{show(value)} is not true` .. (if message then ` : {message}` else ""))
	end
end

function unittest.assertFalse(value, message: string?)
	if value then
		unittest.fail(`{show(value)} is not false` .. (if message then ` : {message}` else ""))
	end
end

function unittest.assertIsNone(value, message: string?)
	if not pylib.isNull(value) then
		unittest.fail(`{show(value)} is not None` .. (if message then ` : {message}` else ""))
	end
end

function unittest.assertIn(item, container, message: string?)
	local found = false
	if type(container) == "string" then
		found = string.find(container, item, 1, true) ~= nil
	else
		for k, v in container do
			if pylib.equal(v, item) or (type(item) == "string" and k == item) then
				found = true
			end
		end
	end
	if not found then
		unittest.fail(`{show(item)} not found in {show(container)}` .. (if message then ` : {message}` else ""))
	end
end

function unittest.assertNotIn(item, container, message: string?)
	local ok = pcall(unittest.assertIn, item, container)
	if ok then
		unittest.fail(`{show(item)} unexpectedly found in {show(container)}` .. (if message then ` : {message}` else ""))
	end
end

function unittest.assertStartsWith(text: string, prefix: string, message: string?)
	if not pylib.startsWith(text, prefix) then
		unittest.fail(`{show(text)} does not start with {show(prefix)}` .. (if message then ` : {message}` else ""))
	end
end

function unittest.assertAlmostEqual(actual: number, expected: number, places: number?)
	if math.abs(actual - expected) >= 0.5 * 10 ^ -(places or 7) then
		unittest.fail(`{actual} != {expected} within {places or 7} places`)
	end
end

--- Calls `body` and asserts it raised; with `pattern` (a Lua pattern, plain-text find first) the message must match.
--- Returns the raised value.
function unittest.assertRaises(body: () -> (), pattern: string?, message: string?)
	local ok, err = pcall(body)
	if ok then
		unittest.fail("did not raise" .. (if message then ` : {message}` else ""))
	end
	if pattern then
		local text = if type(err) == "table" then show(err) else tostring(err)
		if not string.find(text, pattern, 1, true) and not string.find(text, pattern) then
			unittest.fail(`raised {show(text)}, which does not match {show(pattern)}`)
		end
	end
	return err
end

--- Runs `body` with environment overrides (see `pylib.envPatch`), restoring them after.
function unittest.withEnv(patch: { [string]: string | boolean }, body: () -> ())
	local saved = pylib.envPatch
	local merged = table.clone(saved)
	for k, v in patch do
		merged[k] = if v == "" then false else v
	end
	pylib.envPatch = merged
	local ok, err = pcall(body)
	pylib.envPatch = saved
	if not ok then
		error(err, 0)
	end
end

function unittest.run()
	local failures, errors = {}, {}
	for _, case in cases do
		local ok, err = pcall(case.body)
		if not ok then
			if type(err) == "table" and err.assertion then
				table.insert(failures, `FAIL: {case.name}\n{err.assertion}`)
			else
				table.insert(errors, `ERROR: {case.name}\n{tostring(err)}`)
			end
		end
	end
	for _, report in failures do
		print(report)
	end
	for _, report in errors do
		print(report)
	end
	print(`Ran {#cases} tests`)
	if #failures + #errors == 0 then
		print("OK")
		process.exit(0)
	end
	local parts = {}
	if #failures > 0 then
		table.insert(parts, `failures={#failures}`)
	end
	if #errors > 0 then
		table.insert(parts, `errors={#errors}`)
	end
	print(`FAILED ({table.concat(parts, ", ")})`)
	process.exit(1)
end

return unittest

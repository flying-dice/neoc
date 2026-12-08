--!nocheck
-- The test framework of the executable specs: registration, fixtures, assertions, traceability to the requirements
-- vaults and the runner. Replaces pytest, its markers and spec/harness/traceability.py; run it with spec/run.luau.
--
-- A spec file returns a function that takes the file's `spec` and registers tests:
--
--   return function(spec)
--     spec.test("the process exits with status 1", { story = { "neoc", "004" }, ac = 1 }, function(t)
--       local res = t.sandbox():script(SCRIPT)
--       spec.eq(res.code, 1, res)
--     end)
--   end
--
-- `ac` is a criterion number or a list of them. A test with no story, a story the vault does not have, or a criterion the
-- story does not have stops the run before any test starts (collection fails, as it did under pytest).
--
-- `t` carries the fixtures (`t.sandbox()`, `t.neoc_bin()`, `t.node()`, ... : made on first use, see spec/harness/fixtures.luau
-- and spec/neocloud/fixtures.luau), `t:skip(reason)`, `t:tmp()` (a scratch folder) and `t:cleanup(fn)`.

local proc = require("./proc")
local json = require("@std/json")
local process = require("@lute/process")

local M = {}

M.skipMark = {}

-- -- values in messages -------------------------------------------------------------------------------------------

local function show(v: any, depth: number?): string
	local d = depth or 0
	local ty = type(v)
	if ty == "string" then
		return string.format("%q", v)
	elseif ty == "table" then
		local mt = getmetatable(v)
		if mt and mt.__tostring then
			return tostring(v)
		end
		if d > 4 then
			return "{...}"
		end
		local parts = {}
		local n = #v
		for i = 1, n do
			table.insert(parts, show(v[i], d + 1))
		end
		local keys = {}
		for k in v do
			if type(k) ~= "userdata" and not (type(k) == "number" and k >= 1 and k <= n and math.floor(k) == k) then
				table.insert(keys, k)
			end
		end
		table.sort(keys, function(a, b)
			return tostring(a) < tostring(b)
		end)
		for _, k in keys do
			table.insert(parts, `{tostring(k)} = {show(v[k], d + 1)}`)
		end
		return "{ " .. table.concat(parts, ", ") .. " }"
	end
	return tostring(v)
end
M.show = show

local function same(a: any, b: any): boolean
	if a == b then
		return true
	end
	if type(a) ~= "table" or type(b) ~= "table" then
		return false
	end
	-- @std/json marks arrays and objects with a userdata key: not part of the value
	for k, v in a do
		if type(k) ~= "userdata" and not same(v, b[k]) then
			return false
		end
	end
	for k in b do
		if type(k) ~= "userdata" and a[k] == nil then
			return false
		end
	end
	return true
end
M.same = same

local function ctx(label: any): string
	if label == nil then
		return ""
	end
	return "\n" .. (if type(label) == "string" then label else show(label))
end

-- -- assertions ---------------------------------------------------------------------------------------------------

--- `assert cond`: the label (any value, a Result included) is shown when it fails.
function M.ok(cond: any, label: any)
	if not cond then
		error("assertion failed" .. ctx(label), 2)
	end
end

function M.eq(actual: any, expected: any, label: any)
	if not same(actual, expected) then
		error(`expected {show(expected)}\n     got {show(actual)}{ctx(label)}`, 2)
	end
end

function M.ne(actual: any, unexpected: any, label: any)
	if same(actual, unexpected) then
		error(`did not expect {show(unexpected)}{ctx(label)}`, 2)
	end
end

--- `needle in haystack` for text (plain find) or for a list (an element).
function M.has(haystack: any, needle: any, label: any)
	local found = false
	if type(haystack) == "string" then
		found = string.find(haystack, needle, 1, true) ~= nil
	else
		for _, v in haystack do
			if same(v, needle) then
				found = true
			end
		end
	end
	if not found then
		error(`expected {show(haystack)}\n  to contain {show(needle)}{ctx(label)}`, 2)
	end
end

function M.hasnt(haystack: any, needle: any, label: any)
	local found = false
	if type(haystack) == "string" then
		found = string.find(haystack, needle, 1, true) ~= nil
	else
		for _, v in haystack do
			if same(v, needle) then
				found = true
			end
		end
	end
	if found then
		error(`expected {show(haystack)}\n  not to contain {show(needle)}{ctx(label)}`, 2)
	end
end

--- Lua-pattern match on a string.
function M.matches(text: string, pattern: string, label: any)
	if string.find(text, pattern) == nil then
		error(`expected {show(text)}\n  to match {pattern}{ctx(label)}`, 2)
	end
end

function M.startsWith(text: string, prefix: string, label: any)
	if string.sub(text, 1, #prefix) ~= prefix then
		error(`expected {show(text)}\n  to start with {show(prefix)}{ctx(label)}`, 2)
	end
end

function M.endsWith(text: string, suffix: string, label: any)
	if suffix ~= "" and string.sub(text, -#suffix) ~= suffix then
		error(`expected {show(text)}\n  to end with {show(suffix)}{ctx(label)}`, 2)
	end
end

--- The call raises (`pytest.raises`): returns the error text; fails when it does not raise.
function M.raises(fn: () -> any, label: any): string
	local ok, err = pcall(fn)
	if ok then
		error("expected an error, got none" .. ctx(label), 2)
	end
	return tostring(err)
end

function M.fail(message: string)
	error(message, 2)
end

-- -- text helpers shared by the suites ----------------------------------------------------------------------------

function M.split(text: string, sep: string): { string }
	local out = {}
	local start = 1
	while true do
		local i, j = string.find(text, sep, start, true)
		if i == nil then
			table.insert(out, string.sub(text, start))
			break
		end
		table.insert(out, string.sub(text, start, i - 1))
		start = j + 1
	end
	return out
end

--- Python's `str.split()` with no argument: on runs of whitespace, no empty pieces.
function M.words(text: string): { string }
	local out = {}
	for w in string.gmatch(text, "%S+") do
		table.insert(out, w)
	end
	return out
end

function M.trim(text: string): string
	return (string.gsub(string.gsub(text, "^%s+", ""), "%s+$", ""))
end

function M.replace(text: string, old: string, new: string): string
	return (string.gsub(text, (string.gsub(old, "%p", "%%%0")), (string.gsub(new, "%%", "%%%%"))))
end

function M.count(text: string, needle: string): number
	local n, start = 0, 1
	while true do
		local i, j = string.find(text, needle, start, true)
		if i == nil then
			return n
		end
		n += 1
		start = j + 1
	end
end

function M.startswith(text: string, prefix: string): boolean
	return string.sub(text, 1, #prefix) == prefix
end

function M.endswith(text: string, suffix: string): boolean
	return suffix == "" or string.sub(text, -#suffix) == suffix
end

function M.contains(text: string, needle: string): boolean
	return string.find(text, needle, 1, true) ~= nil
end

function M.lines(text: string): { string }
	local out = M.split(text, "\n")
	if out[#out] == "" then
		table.remove(out)
	end
	return out
end

M.json = json

-- -- registration -------------------------------------------------------------------------------------------------

export type Meta = { story: { string }?, ac: (number | { number })?, tags: { string }?, skip: string? }

local registry: { any } = {}
local providers: { [string]: (any) -> any } = {}
local exits: { () -> () } = {}

--- Fixture providers: `name -> function(t)` giving the value of `t.<name>` (made once per test, on first use).
function M.provide(name: string, fn: (any) -> any)
	providers[name] = fn
end

local factories: { [string]: (any, ...any) -> any } = {}

--- A fixture that is a function: `t.<name>(...)` calls `fn(t, ...)` every time (nothing is cached), as `t.fresh_node("a", kw)`.
function M.provideFactory(name: string, fn: (any, ...any) -> any)
	factories[name] = fn
end

--- Run `fn` at the end of the session (newest first).
function M.onExit(fn: () -> ())
	table.insert(exits, fn)
end

--- A session fixture: made by `make` on first use, kept for the whole run.
function M.session(make: () -> any): () -> any
	local made, value = false, nil
	return function()
		if not made then
			value = make()
			made = true
		end
		return value
	end
end

function M.scope(file: string)
	local s = {}
	for k, v in M do
		s[k] = v
	end
	function s.test(name: string, meta: Meta, fn: (any) -> ())
		table.insert(registry, { file = file, name = name, meta = meta or {}, fn = fn })
	end
	return s
end

--- Python's `parametrize`: one test per case; `name(case)` names it.
function M.each(cases: { any }, register: (any, number) -> ())
	for i, c in cases do
		register(c, i)
	end
end

-- -- the vault ----------------------------------------------------------------------------------------------------

local stories: { [string]: any } = {}

local function loadStory(project: string, sid: string): any
	local key = project .. "/" .. sid
	if stories[key] ~= nil then
		return stories[key] or nil
	end
	local dir = `{proc.repo}/crates/{project}/requirements/stories`
	local found = nil
	if proc.isDir(dir) then
		for _, e in proc.list(dir) do
			if string.sub(e.name, 1, #sid + 1) == sid .. "-" and string.sub(e.name, -3) == ".md" then
				found = e.name
				break
			end
		end
	end
	if found == nil then
		stories[key] = false
		return nil
	end
	local text = proc.read(`{dir}/{found}`)
	local title = found
	local items: { string } = {}
	local inAc = false
	for line in string.gmatch(text .. "\n", "([^\n]*)\n") do
		if string.sub(line, 1, 2) == "# " and title == found then
			title = M.trim(string.sub(line, 3))
		end
		if string.sub(line, 1, 22) == "## Acceptance criteria" then
			inAc = true
		elseif inAc and (string.sub(line, 1, 15) == "**Status today:" or string.sub(line, 1, 3) == "## ") then
			inAc = false
		elseif inAc then
			if string.sub(line, 1, 2) == "- " then
				table.insert(items, M.trim(string.sub(line, 3)))
			elseif string.sub(line, 1, 2) == "  " and #items > 0 and M.trim(line) ~= "" then
				items[#items] ..= " " .. M.trim(line)
			end
		end
	end
	local st = { project = project, sid = sid, title = title, criteria = items, file = found }
	stories[key] = st
	return st
end

local function refs(test: any): { { string | number } }
	local out = {}
	local meta = test.meta
	if meta.story == nil then
		error("no story marker")
	end
	local project, sid = meta.story[1], meta.story[2]
	if project == nil or sid == nil then
		error("story needs { project, story id }")
	end
	local ac = meta.ac
	if ac == nil then
		error("story marker needs ac = <criterion number>")
	end
	if type(ac) == "number" then
		ac = { ac }
	end
	for _, n in ac do
		table.insert(out, { project, tostring(sid), n })
	end
	-- a test that serves a second story: also = { { project, story id, criterion number }, ... }
	for _, extra in meta.also or {} do
		table.insert(out, { extra[1], tostring(extra[2]), extra[3] })
	end
	return out
end

-- -- running ------------------------------------------------------------------------------------------------------

local function matchesFilter(test: any, filters: { string }, ids: { [string]: boolean }, label: string): boolean
	local full = test.file .. "::" .. test.name
	if next(ids) ~= nil then
		-- exact ids (`<suite>/<file>::<name>`, what the receipts name) select; filters then add to them
		if ids[label .. "/" .. full] then
			return true
		end
		if #filters == 0 then
			return false
		end
	elseif #filters == 0 then
		return true
	end
	for _, f in filters do
		if string.find(full, f, 1, true) then
			return true
		end
	end
	return false
end

local function trace(err: any): string
	if type(err) == "table" and err.skip ~= nil then
		return err
	end
	return tostring(err) .. "\n" .. debug.traceback("", 2)
end

--- Run the registered tests. `opts`: filters (substrings of `file::name`), report (print the criterion table), list.
function M.run(opts: { filters: { string }?, ids: { string }?, report: boolean?, list: boolean?, label: string? }): (number, { any })
	local filters = opts.filters or {}
	-- collection: traceability problems stop the run
	local problems = {}
	for _, test in registry do
		local ok, found = pcall(refs, test)
		local id = test.file .. "::" .. test.name
		if not ok then
			table.insert(problems, `{id}: {tostring(found)}`)
		else
			for _, r in found do
				local st = loadStory(r[1], r[2])
				if st == nil then
					table.insert(problems, `{id}: no story {r[2]}-*.md in crates/{r[1]}/requirements/stories`)
				elseif r[3] < 1 or r[3] > #st.criteria then
					table.insert(problems, `{id}: story {r[2]} ({st.title}) has {#st.criteria} acceptance criteria, not {r[3]}`)
				end
			end
		end
	end
	if #problems > 0 then
		print("traceability check failed:\n  " .. table.concat(problems, "\n  "))
		return 2, {}
	end
	local selected = {}
	local ids: { [string]: boolean } = {}
	for _, id in opts.ids or {} do
		ids[id] = true
	end
	for _, test in registry do
		if matchesFilter(test, filters, ids, opts.label or "spec") then
			table.insert(selected, test)
		end
	end
	if #selected == 0 then
		print(`no test matches: {table.concat(filters, ", ")}{if next(ids) then " (and the --id list)" else ""} ({#registry} loaded)`)
		return 2, {}
	end
	if opts.list then
		for _, test in selected do
			print(`{test.file}::{test.name}`)
		end
		print(`{#selected} tests`)
		return 0, {}
	end

	local counts = { PASS = 0, FAIL = 0, SKIP = 0 }
	local failures = {}
	local outcomes: { [any]: string } = {}
	local started = proc.clock()
	local results = {}
	for i, test in selected do
		local testStarted = proc.clock()
		local t = {}
		local cleanups: { () -> () } = {}
		local made: { [string]: any } = {}
		t.name = test.name
		function t:skip(reason: string)
			error({ skip = reason }, 0)
		end
		function t:cleanup(fn: () -> ())
			table.insert(cleanups, fn)
		end
		local tmpCount = 0
		function t:tmp(): string
			tmpCount += 1
			local dir = `{proc.scratch()}/t{i}-{tmpCount}`
			proc.mkdirp(dir)
			return dir
		end
		-- fixtures are functions (`t.sandbox()`): a metamethod cannot yield, and making one runs processes
		setmetatable(t, {
			__index = function(self, key)
				local factory = factories[key]
				if factory ~= nil then
					return function(...)
						return factory(self, ...)
					end
				end
				local make = providers[key]
				if make == nil then
					return nil
				end
				return function()
					if made[key] == nil then
						made[key] = { make(self) }
					end
					return made[key][1]
				end
			end,
		})
		local status, detail = "PASS", nil
		if test.meta.skip then
			status, detail = "SKIP", test.meta.skip
		else
			local ok, err = xpcall(test.fn, trace, t)
			if not ok then
				if type(err) == "table" and err.skip ~= nil then
					status, detail = "SKIP", err.skip
				else
					status, detail = "FAIL", tostring(err)
				end
			end
		end
		for j = #cleanups, 1, -1 do
			local ok, err = pcall(cleanups[j])
			if not ok and status == "PASS" then
				status, detail = "FAIL", "teardown: " .. tostring(err)
			end
		end
		counts[status] += 1
		outcomes[test] = status
		table.insert(results, {
			id = `{opts.label or "spec"}/{test.file}::{test.name}`,
			outcome = if status == "PASS" then "passed" elseif status == "FAIL" then "failed" else "skipped",
			seconds = math.floor((proc.clock() - testStarted) * 1000 + 0.5) / 1000,
		})
		print(`{status} {test.file}::{test.name}` .. (if status == "SKIP" then ` ({detail})` else ""))
		if status == "FAIL" then
			print(detail)
			table.insert(failures, `{test.file}::{test.name}`)
		end
	end
	for i = #exits, 1, -1 do
		pcall(exits[i])
	end
	if opts.report then
		M.report(selected, outcomes)
	end
	print("")
	if #failures > 0 then
		print("FAILED:")
		for _, f in failures do
			print("  " .. f)
		end
	end
	print(
		`{opts.label or "spec"}: {counts.PASS} passed, {counts.FAIL} failed, {counts.SKIP} skipped in {string.format("%.1f", proc.clock() - started)}s`
	)
	return (if counts.FAIL > 0 then 1 else 0), results
end

local function short(text: string): string
	text = string.gsub(text, "[`*]", "")
	if #text > 90 then
		return string.sub(text, 1, 89) .. "..."
	end
	return text
end

local ORDER = { "FAIL", "NOT RUN", "SKIP", "PASS" }

function M.report(selected: { any }, outcomes: { [any]: string })
	local byAc: { [string]: { { string } } } = {}
	local projects, seen = {}, {}
	for _, test in selected do
		for _, r in refs(test) do
			local key = `{r[1]}/{r[2]}/{r[3]}`
			byAc[key] = byAc[key] or {}
			table.insert(byAc[key], { test.file .. "::" .. test.name, outcomes[test] or "NOT RUN" })
			if not seen[r[1]] then
				seen[r[1]] = true
				table.insert(projects, r[1])
			end
		end
	end
	print("\n=== spec report: acceptance criteria and the tests that encode them ===")
	local totals: { [string]: number } = {}
	for _, project in projects do
		print(`\n== {project} ==`)
		local dir = `{proc.repo}/crates/{project}/requirements/stories`
		for _, e in proc.list(dir) do
			local sid = string.match(e.name, "^(%d%d%d)%-.*%.md$")
			local st = sid and loadStory(project, sid)
			if st then
				local counts: { [string]: number } = {}
				local lines = {}
				for n, text in st.criteria do
					local tests = byAc[`{project}/{sid}/{n}`]
					if tests == nil then
						table.insert(lines, string.format("    AC%-2d NO TEST  %s", n, short(text)))
						counts["NO TEST"] = (counts["NO TEST"] or 0) + 1
						totals["NO TEST"] = (totals["NO TEST"] or 0) + 1
					else
						local worst = "PASS"
						for _, state in ORDER do
							local hit = false
							for _, tt in tests do
								if tt[2] == state then
									hit = true
								end
							end
							if hit then
								worst = state
								break
							end
						end
						table.insert(lines, string.format("    AC%-2d %-8s %s", n, worst, short(text)))
						for _, tt in tests do
							table.insert(lines, `           - {tt[1]} [{tt[2]}]`)
							counts[tt[2]] = (counts[tt[2]] or 0) + 1
							totals[tt[2]] = (totals[tt[2]] or 0) + 1
						end
					end
				end
				local keys = {}
				for k, v in counts do
					table.insert(keys, `{v} {k}`)
				end
				table.sort(keys)
				print(`  {sid} {st.title} ({if #keys > 0 then table.concat(keys, ", ") else "no tests"})`)
				for _, l in lines do
					print(l)
				end
			end
		end
	end
	local keys = {}
	for k, v in totals do
		table.insert(keys, `{v} {k}`)
	end
	table.sort(keys)
	print("\ntotals by test x criterion: " .. table.concat(keys, ", "))
end

--- The count of registered tests (for the runner's own checks).
function M.count_registered(): number
	return #registry
end

return M

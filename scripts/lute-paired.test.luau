-- Unit tests for scripts/lute-paired.luau: how `lute test`'s output is read, and every way the verdict fails closed.
--   scripts/lute.sh run scripts/lute-paired.test.luau
-- No process runs here: the verdict is a function of what both runtimes reported.

local json = require("@std/json")
local test = require("@std/test")
local runner = require("@std/test/runner")
local paired = require("./lute-paired")

local function side(total: number, failures: { string }?): paired.Side
	local failed = #(failures or {})
	return { total = total, passed = total - failed, failed = failed, failures = failures or {} }
end

local function entry(file: string, total: number, failures: { string }?): paired.NeocEntry
	local failed = #(failures or {})
	return {
		file = file,
		cases = total,
		casesPassed = total - failed,
		casesFailed = failed,
		failedCases = failures or {},
	}
end

local EXCEPTION = "LuauTypeofModuleSuite.typeofModuleReturnsTable"
local EXCEPTIONS: paired.Exceptions = { ["std/luau.test.luau"] = { why = "decision 032", cases = { EXCEPTION } } }

--- A matching pair over a.test.luau (5 cases) and std/luau.test.luau (3 cases, one excepted on neoc); `change` edits it.
local function verdict(change: ((paired.Input) -> ())?): paired.Verdict
	local input: paired.Input = {
		discovered = { "batteries/a.test.luau", "std/luau.test.luau" },
		lute = { ["batteries/a.test.luau"] = side(5), ["std/luau.test.luau"] = side(3) },
		luteWhy = {},
		luteAggregate = side(8),
		neoc = {
			["batteries/a.test.luau"] = entry("batteries/a.test.luau", 5),
			["std/luau.test.luau"] = entry("std/luau.test.luau", 3, { EXCEPTION }),
		},
		exceptions = EXCEPTIONS,
		-- the production policy: a canonical baseline and exactly the approved exceptions
		baseline = { "batteries/a.test.luau", "std/luau.test.luau" },
		baselineCases = { ["batteries/a.test.luau"] = 5, ["std/luau.test.luau"] = 3 },
		approved = EXCEPTIONS,
	}
	if change then
		change(input)
	end
	return paired.judge(input)
end

local function has(v: paired.Verdict, text: string): boolean
	for _, problem in v.problems do
		if string.find(problem, text, 1, true) then
			return true
		end
	end
	return false
end

test.suite("parseLute", function(suite)
	suite:case("reads the totals and failed cases through colours and CRLF", function(check)
		local out = "\27[31m  FAIL \27[1mFsSuite.link\27[0m\r\n\tx\r\n\27[1mResults: \27[32m3 passed\27[39m, \27[31m1 failed\27[39m of 4\r\n"
		local parsed = paired.parseLute(out)
		check.neq(parsed, nil)
		check.eq((parsed :: paired.Side).total, 4)
		check.eq((parsed :: paired.Side).passed, 3)
		check.eq((parsed :: paired.Side).failures[1], "FsSuite.link")
	end)
	suite:case("has no result without a Results line or when the parts do not add up", function(check)
		check.eq(paired.parseLute("Error loading tests/std/x.test.luau: boom\n"), nil)
		check.eq(paired.parseLute("Results: 2 passed, 1 failed of 4\n"), nil)
	end)
end)

test.suite("judge", function(suite)
	suite:case("passes a matching pair and names the exception, not counting it as a pass", function(check)
		local v = verdict()
		check.eq(v.ok, true)
		check.eq(#v.problems, 0)
		check.eq(v.luteCases, 8)
		check.eq(v.neocCases, 8)
		check.eq(v.neocPassed, 7)
		check.eq(v.exceptional, 1)
		check.eq(v.lines[2], "EXCP  std/luau.test.luau  lute 3/3  neoc 2/3  (1 expected exception(s))")
	end)
	suite:case("fails a file Lute did not finish", function(check)
		local v = verdict(function(i)
			i.lute["batteries/a.test.luau"] = nil
			i.luteWhy["batteries/a.test.luau"] = "no 'Results:' line"
		end)
		check.eq(v.ok, false)
		check.eq(has(v, "Lute did not complete it: no 'Results:' line"), true)
	end)
	suite:case("fails a file neoc omitted, one it timed out on, and a missing scoreboard report", function(check)
		local omitted = verdict(function(i)
			(i.neoc :: any)["batteries/a.test.luau"] = nil
		end)
		check.eq(has(omitted, "neoc did not run it"), true)
		local timed = verdict(function(i)
			(i.neoc :: any)["batteries/a.test.luau"].timedOut = true
		end)
		check.eq(has(timed, "neoc timed out"), true)
		check.eq(has(verdict(function(i)
			i.neoc = nil
		end), "wrote no report"), true)
	end)
	suite:case("fails a file neoc ran that was not discovered", function(check)
		local v = verdict(function(i)
			(i.neoc :: any)["std/extra.test.luau"] = entry("std/extra.test.luau", 1)
		end)
		check.eq(has(v, "neoc ran std/extra.test.luau"), true)
	end)
	suite:case("fails zero cases and counts that are missing", function(check)
		check.eq(has(verdict(function(i)
			i.lute["batteries/a.test.luau"] = side(0)
			i.luteAggregate = side(3)
		end), "Lute ran no case"), true)
		check.eq(has(verdict(function(i)
			(i.neoc :: any)["batteries/a.test.luau"] = { file = "batteries/a.test.luau", reason = "timed out" }
		end), "neoc reported no case counts"), true)
		-- the scoreboard writes JSON null (a truthy userdata once read back) for the counts of a file it could not count
		check.eq(has(verdict(function(i)
			(i.neoc :: any)["batteries/a.test.luau"] = {
				file = "batteries/a.test.luau",
				reason = "timed out",
				cases = json.null,
				casesPassed = json.null,
				casesFailed = json.null,
			}
		end), "neoc reported no case counts: timed out"), true)
		check.eq(has(verdict(function(i)
			(i.neoc :: any)["batteries/a.test.luau"] = entry("batteries/a.test.luau", 0)
		end), "neoc ran no case"), true)
	end)
	suite:case("fails any failed case on Lute", function(check)
		local v = verdict(function(i)
			i.lute["batteries/a.test.luau"] = side(5, { "ASuite.broken" })
		end)
		check.eq(has(v, "Lute failed 1 case(s): ASuite.broken"), true)
	end)
	suite:case("fails an unexpected failure on neoc and an exception that is not listed", function(check)
		local v = verdict(function(i)
			(i.neoc :: any)["batteries/a.test.luau"] = entry("batteries/a.test.luau", 5, { "ASuite.broken" })
		end)
		check.eq(has(v, "neoc fails outside its exceptions: ASuite.broken"), true)
		local other = verdict(function(i)
			(i.neoc :: any)["std/luau.test.luau"] = entry("std/luau.test.luau", 3, { EXCEPTION, "LuauOther.case" })
		end)
		check.eq(has(other, "neoc fails outside its exceptions: LuauOther.case"), true)
	end)
	suite:case("fails an excepted case that passes, and an exception for a file that never ran", function(check)
		local stale = verdict(function(i)
			(i.neoc :: any)["std/luau.test.luau"] = entry("std/luau.test.luau", 3)
		end)
		check.eq(has(stale, "excepted cases that now pass"), true)
		local gone = verdict(function(i)
			i.exceptions = { ["std/gone.test.luau"] = { why = "x", cases = { "A.b" } } }
		end)
		check.eq(has(gone, "lists std/gone.test.luau, which was not run"), true)
	end)
	suite:case("fails when the two runtimes ran different numbers of cases", function(check)
		local v = verdict(function(i)
			(i.neoc :: any)["batteries/a.test.luau"] = entry("batteries/a.test.luau", 4)
		end)
		check.eq(has(v, "case counts differ: Lute 5, neoc 4"), true)
	end)
	suite:case("fails a reporter that counts more failures than it names", function(check)
		local v = verdict(function(i)
			local e = entry("batteries/a.test.luau", 5)
			e.casesFailed = 1
			e.casesPassed = 4
			(i.neoc :: any)["batteries/a.test.luau"] = e
		end)
		check.eq(has(v, "neoc counts 1 failed but names 0"), true)
	end)
	suite:case("fails when Lute's own discovery disagrees or gave no total, and when nothing was discovered", function(check)
		check.eq(has(verdict(function(i)
			i.luteAggregate = side(9)
		end), "Lute's own discovery runs 9 cases"), true)
		check.eq(has(verdict(function(i)
			i.luteAggregate = nil
		end), "gave no totals"), true)
		local empty = verdict(function(i)
			i.discovered = {}
			i.lute = {}
			i.neoc = {}
			i.exceptions = {}
			i.luteAggregate = side(0)
		end)
		check.eq(has(empty, "no test file was discovered"), true)
	end)
end)

test.suite("surface", function(suite)
	local VARIANCES = { ["system.cpus"] = "story 030" }
	local function surface(change: ((paired.Surface) -> ())?): paired.Verdict
		local value: paired.Surface = {
			lute = { "fs.exists:function", "system.cpus:function", "system.os:string" },
			neoc = { "fs.exists:function", "system.os:string" },
			variances = VARIANCES,
		}
		if change then
			change(value)
		end
		return verdict(function(i)
			i.surface = value
		end)
	end

	suite:case("passes when neoc lacks only a recorded variance, and says so", function(check)
		local v = surface()
		check.eq(v.ok, true)
		check.eq(v.surfaceMembers, 3)
		check.eq(v.surfaceVariances, 1)
	end)
	suite:case("fails a member only Lute has, one only neoc has, and one of another type", function(check)
		check.eq(has(surface(function(s)
			s.variances = {}
		end), "public member system.cpus (function) is on Lute and missing on neoc"), true)
		check.eq(has(surface(function(s)
			s.neoc = { "fs.exists:function", "system.os:string", "fs.extra:function" }
		end), "public member fs.extra (function) is on neoc and not on Lute"), true)
		check.eq(has(surface(function(s)
			s.neoc = { "fs.exists:function", "system.os:number" }
		end), "system.os is string on Lute and number on neoc"), true)
	end)
	suite:case("fails a closed variance and one naming a member Lute never had", function(check)
		check.eq(has(surface(function(s)
			s.neoc = { "fs.exists:function", "system.cpus:function", "system.os:string" }
		end), "which neoc now has: remove the entry"), true)
		check.eq(has(surface(function(s)
			s.variances = { ["system.cpus"] = "x", ["fs.gone"] = "y" }
		end), "lists fs.gone, which Lute does not have"), true)
	end)
	suite:case("fails a probe that gave no members", function(check)
		check.eq(has(surface(function(s)
			s.neoc = nil
		end), "gave no members on one runtime"), true)
	end)
end)

test.suite("review findings", function(suite)
	local APPROVED: paired.Exceptions = EXCEPTIONS

	suite:case("a pinned file missing from the tree fails even when both runtimes agree on what is left", function(check)
		local v = verdict(function(i)
			i.baseline = { "batteries/a.test.luau", "std/luau.test.luau", "std/gone.test.luau" }
		end)
		check.eq(has(v, "the pinned test file std/gone.test.luau is missing from the tree"), true)
		-- an addition to the tree is not a failure
		check.eq(verdict(function(i)
			i.baseline = { "std/luau.test.luau" }
		end).ok, true)
	end)
	suite:case("a whole missing subtree (every batteries file) fails through the baseline", function(check)
		local v = verdict(function(i)
			i.baseline = { "batteries/a.test.luau", "batteries/b.test.luau", "std/luau.test.luau" }
			i.discovered = { "std/luau.test.luau" }
			i.lute = { ["std/luau.test.luau"] = side(3) }
			i.luteAggregate = side(3)
			i.neoc = { ["std/luau.test.luau"] = entry("std/luau.test.luau", 3, { EXCEPTION }) }
		end)
		check.eq(has(v, "batteries/a.test.luau is missing"), true)
		check.eq(has(v, "batteries/b.test.luau is missing"), true)
	end)
	suite:case("the scoreboard's report is read, rejecting a file listed twice and a wrong total", function(check)
		local rows, problems = paired.readReport({
			total = 3,
			results = { entry("a", 1), entry("a", 1) },
		})
		check.neq(rows, nil)
		check.eq(#problems, 2)
		check.eq(problems[1], "neoc's scoreboard report lists a twice")
		check.eq(problems[2], "neoc's scoreboard report says 3 files but holds 2 rows")
		local none, why = paired.readReport({})
		check.eq(none, nil)
		check.eq(#why, 1)
		local _, nofile = paired.readReport({ total = 1, results = { { cases = 1 } } })
		check.eq(nofile[1], "neoc's scoreboard report has a row with no file (row 1)")
	end)
	suite:case("an exit status or a signal that is not a clean 0 is never trusted", function(check)
		check.eq(paired.boardStatus("x", 0, nil), nil)
		check.eq(paired.boardStatus("x", 1, nil), "x exited 1")
		check.eq(paired.boardStatus("x", 0, "SIGKILL"), "x was ended by signal SIGKILL")
		check.eq(paired.boardStatus("x", nil, nil), "x exited nil")
		local v = verdict(function(i)
			i.neocProblems = { "neoc's scoreboard exited 1" }
		end)
		check.eq(v.ok, false)
		check.eq(has(v, "neoc's scoreboard exited 1"), true)
	end)
	suite:case("Lute's own discovery failing a case fails the gate even when its total matches", function(check)
		local v = verdict(function(i)
			i.luteAggregate = side(8, { "ASuite.broken" })
		end)
		check.eq(has(v, "fails 1 case(s): ASuite.broken"), true)
	end)
	suite:case("only the approved three exceptions are accepted in the pinned gate", function(check)
		check.eq(verdict(function(i)
			i.approved = APPROVED
		end).ok, true)
		local fourth = verdict(function(i)
			i.approved = APPROVED
			i.exceptions = {
				["std/luau.test.luau"] = { why = "x", cases = { EXCEPTION, "LuauOther.case" } },
			}
			i.neoc = {
				["batteries/a.test.luau"] = entry("batteries/a.test.luau", 5),
				["std/luau.test.luau"] = entry("std/luau.test.luau", 3, { EXCEPTION, "LuauOther.case" }),
			}
		end)
		check.eq(fourth.ok, false)
		check.eq(has(fourth, "not the three approved neoc exceptions"), true)
		check.eq(paired.APPROVED["std/luau.test.luau"].cases[3], "LuauTypeofModuleSuite.typeofModuleReturnsTypepackWithVariadicTail")
	end)
end)

test.suite("policy and report", function(suite)
	local NL = string.char(10)
	local function joined(lines: { string }): string
		return table.concat(lines, NL)
	end
	local function why(text: string?): string?
		local _, reason = paired.parseBaseline(text)
		return reason
	end

	suite:case("a missing neoc report fails every file, never PAIR or EXCP", function(check)
		local v = verdict(function(i)
			i.neoc = nil
		end)
		check.eq(v.ok, false)
		check.eq(has(v, "batteries/a.test.luau: neoc's report is missing"), true)
		check.eq(has(v, "std/luau.test.luau: neoc's report is missing"), true)
		check.eq(string.sub(v.lines[1], 1, 5), "FAIL ")
		check.eq(string.sub(v.lines[2], 1, 5), "FAIL ")
	end)
	suite:case("reports the files each runtime completed, with its case totals", function(check)
		local v = verdict()
		check.eq(v.luteFiles, 2)
		check.eq(v.neocFiles, 2)
		local partial = verdict(function(i)
			i.lute["batteries/a.test.luau"] = nil
			i.luteWhy["batteries/a.test.luau"] = "no 'Results:' line"
			;(i.neoc :: any)["batteries/a.test.luau"] = nil
		end)
		check.eq(partial.luteFiles, 1)
		check.eq(partial.neocFiles, 1)
		local text = joined(partial.lines)
		check.neq(string.find(text, "Lute: 3 passed of 3 cases, 1 of 2 files completed", 1, true), nil)
		check.neq(string.find(text, "neoc: 2 passed of 3 cases, 1 of 2 files completed", 1, true), nil)
	end)
	suite:case("the production gate fails closed without a canonical baseline or approved exceptions", function(check)
		check.eq(has(verdict(function(i)
			i.baseline = nil
		end), "baseline scripts/lute-paired.baseline.txt was not given"), true)
		check.eq(has(verdict(function(i)
			i.baseline = {}
		end), "was not given"), true)
		check.eq(has(verdict(function(i)
			i.baseline = nil
			i.baselineProblem = "it is missing or unreadable"
		end), "cannot be used: it is missing or unreadable"), true)
		check.eq(has(verdict(function(i)
			i.approved = nil
		end), "approved exceptions were not given"), true)
	end)
	suite:case("a custom fixture policy is explicit, skips those checks and says so", function(check)
		local v = verdict(function(i)
			i.custom = true
			i.baseline = nil
			i.approved = nil
			i.exceptions = {}
			i.neoc = {
				["batteries/a.test.luau"] = entry("batteries/a.test.luau", 5),
				["std/luau.test.luau"] = entry("std/luau.test.luau", 3),
			}
		end)
		check.eq(v.ok, true)
		check.neq(string.find(joined(v.lines), "Policy: CUSTOM fixture policy", 1, true), nil)
		check.eq(string.find(joined(verdict().lines), "CUSTOM", 1, true), nil)
	end)
	suite:case("parseBaseline reads files with their case counts and refuses anything unusable", function(check)
		local files, _, cases = paired.parseBaseline(joined({ "std/a.test.luau 4", "", "batteries/b/c.test.luau   12" }))
		check.eq(#(files :: { string }), 2)
		check.eq((cases :: { [string]: number })["batteries/b/c.test.luau"], 12)
		check.eq(why(nil), "it is missing or unreadable")
		check.eq(why(joined({ "", "  " })), "it names no file")
		check.eq(why("std/a.test.luau"), "line 1 is not '<std/ or batteries/ *.test.luau path> <cases>': std/a.test.luau")
		check.eq(why("std/a.test.luau 0"), "line 1 is not '<std/ or batteries/ *.test.luau path> <cases>': std/a.test.luau 0")
		check.eq(why("std/a.test.luau many"), "line 1 is not '<std/ or batteries/ *.test.luau path> <cases>': std/a.test.luau many")
		check.eq(why("lute/a.test.luau 3"), "line 1 is not '<std/ or batteries/ *.test.luau path> <cases>': lute/a.test.luau 3")
		check.eq(why("std/../x.test.luau 3"), "line 1 is not '<std/ or batteries/ *.test.luau path> <cases>': std/../x.test.luau 3")
		check.eq(why(joined({ "std/a.test.luau 1", "std/a.test.luau 1" })), "line 2 repeats std/a.test.luau")
	end)
	suite:case("a case removed or disabled in a pinned file that is still there fails, on either runtime", function(check)
		-- Lute and neoc both run 4 of the pinned 5 cases: the files agree with each other and the tree has the file
		local both = verdict(function(i)
			i.lute["batteries/a.test.luau"] = side(4)
			i.luteAggregate = side(7)
			;(i.neoc :: any)["batteries/a.test.luau"] = entry("batteries/a.test.luau", 4)
		end)
		check.eq(both.ok, false)
		check.eq(has(both, "Lute ran 4 cases, the pinned baseline says 5"), true)
		check.eq(has(both, "neoc ran 4 cases, the pinned baseline says 5"), true)
		-- a file with more cases than pinned fails too: the baseline is re-pinned deliberately
		check.eq(has(verdict(function(i)
			i.lute["batteries/a.test.luau"] = side(6)
			i.luteAggregate = side(9)
			;(i.neoc :: any)["batteries/a.test.luau"] = entry("batteries/a.test.luau", 6)
		end), "pinned baseline says 5"), true)
		-- a baseline file with no pinned count is itself a failure
		check.eq(has(verdict(function(i)
			i.baselineCases = { ["std/luau.test.luau"] = 3 }
		end), "batteries/a.test.luau has no case count in the baseline"), true)
	end)
	suite:case("an added file is discovered and judged with no pinned count", function(check)
		local v = verdict(function(i)
			table.insert(i.discovered, "std/new.test.luau")
			i.lute["std/new.test.luau"] = side(7)
			i.luteAggregate = side(15)
			;(i.neoc :: any)["std/new.test.luau"] = entry("std/new.test.luau", 7)
		end)
		check.eq(v.ok, true)
		check.eq(v.luteCases, 15)
	end)
	suite:case("a surface module unavailable on both sides fails, never counts as a matching member", function(check)
		local function surfaceWith(lute: { string }, neoc: { string }): paired.Verdict
			return verdict(function(i)
				i.surface = { lute = lute, neoc = neoc, variances = {} }
			end)
		end
		local both = surfaceWith({ "fs.exists:function", "crypto:unavailable" }, { "fs.exists:function", "crypto:unavailable" })
		check.eq(both.ok, false)
		check.eq(has(both, "the crypto module is unavailable on Lute"), true)
		check.eq(has(both, "the crypto module is unavailable on neoc"), true)
		check.eq(has(surfaceWith({ "fs.exists:function" }, { "fs.exists:function", "net:unavailable" }), "the net module is unavailable on neoc"), true)
		check.eq(surfaceWith({ "fs.exists:function" }, { "fs.exists:function" }).ok, true)
	end)
end)

runner.runRegisteredTests()

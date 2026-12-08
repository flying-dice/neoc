-- A small Gherkin runner for the specs of this repository's own scripts (scripts/features/*.feature), in place of behave:
--
--   scripts/lute.sh run scripts/gherkin.luau [folder-or-feature-file ...]     (default: scripts/features)
--
-- It reads Feature, Background, Scenario, Scenario Outline with Examples tables, and Given/When/Then/And/But steps, and
-- runs each scenario against the step definitions in scripts/features/steps/*.luau (a step is matched by its text with
-- `{name}` parameters, as behave's default parser matches it). Every scenario gets a temporary Git repository,
-- `context.repo`, removed afterwards, and a `context` table to keep its state in. Exit status: 0 when every scenario
-- passes, 1 when one fails. Prints each scenario and, for a failed one, the step and its error.

local process = require("@lute/process")
local tooling = require("./tooling")

type Context = { [string]: any }
type StepFn = (Context, ...string) -> ()
type Step = { text: string, keyword: string, line: number }
type Scenario = { name: string, steps: { Step }, line: number }

local features = {}

local definitions: { { pattern: string, fn: StepFn } } = {}

--- Registers a step definition: `{name}` in the text stands for any run of characters, passed to `fn` in order.
function features.step(text: string, fn: StepFn)
	local escaped = string.gsub(text, "[%^%$%(%)%%%.%[%]%*%+%-%?]", "%%%0")
	local pattern = "^" .. string.gsub(escaped, "{[%w_]+}", "(.-)") .. "$"
	table.insert(definitions, { pattern = pattern, fn = fn })
end

local function parseFeature(text: string): (string, { Step }, { Scenario })
	local name = ""
	local background: { Step } = {}
	local scenarios: { Scenario } = {}
	local current: Scenario? = nil
	local inBackground = false
	local outline: { name: string, steps: { Step }, line: number, headers: { string }?, rows: { { string } } }? = nil
	local inExamples = false

	local function finishOutline()
		if outline == nil then
			return
		end
		if #outline.rows == 0 then
			-- an outline that expands to no case is a failure: a scenario with no steps says so
			table.insert(scenarios, { name = `{outline.name} -- no examples`, steps = {}, line = outline.line })
		end
		for n, row in outline.rows do
			local steps: { Step } = {}
			for _, step in outline.steps do
				local replaced = step.text
				for i, header in outline.headers or {} do
					replaced = string.gsub(replaced, `<{header}>`, (string.gsub(row[i], "%%", "%%%%")))
				end
				table.insert(steps, { text = replaced, keyword = step.keyword, line = step.line })
			end
			table.insert(scenarios, { name = `{outline.name} -- @{n}`, steps = steps, line = outline.line })
		end
		outline = nil
		inExamples = false
	end

	for n, raw in tooling.lines(text) do
		local line = tooling.trim(raw)
		if line == "" or string.sub(line, 1, 1) == "#" then
			continue
		end
		local featureName = string.match(line, "^Feature:%s*(.*)$")
		local scenarioName = string.match(line, "^Scenario:%s*(.*)$")
		local outlineName = string.match(line, "^Scenario Outline:%s*(.*)$")
		if featureName then
			name = featureName
		elseif string.match(line, "^Background:") then
			inBackground = true
		elseif scenarioName or outlineName then
			finishOutline()
			inBackground = false
			if outlineName then
				outline = { name = outlineName, steps = {}, line = n, headers = nil, rows = {} }
				current = nil
			else
				current = { name = scenarioName :: string, steps = {}, line = n }
				table.insert(scenarios, current :: Scenario)
			end
		elseif string.match(line, "^Examples:") then
			inExamples = true
		elseif string.sub(line, 1, 1) == "|" then
			local cells = {}
			for cell in string.gmatch(string.sub(line, 2), "([^|]*)|") do
				table.insert(cells, tooling.trim(cell))
			end
			if outline and inExamples then
				if outline.headers == nil then
					outline.headers = cells
				else
					table.insert(outline.rows, cells)
				end
			end
		else
			local keyword, stepText = string.match(line, "^(%a+)%s+(.*)$")
			if keyword == "Given" or keyword == "When" or keyword == "Then" or keyword == "And" or keyword == "But" then
				local step = { text = stepText :: string, keyword = keyword, line = n }
				if inBackground then
					table.insert(background, step)
				elseif outline and not inExamples then
					table.insert(outline.steps, step)
				elseif current then
					table.insert(current.steps, step)
				end
			end
		end
	end
	finishOutline()
	return name, background, scenarios
end

local function runStep(context: Context, step: Step): string?
	for _, definition in definitions do
		local captures = { string.match(step.text, definition.pattern) }
		if #captures > 0 or string.match(step.text, definition.pattern) ~= nil then
			local ok, err = pcall(definition.fn, context, table.unpack(captures))
			if ok then
				return nil
			end
			return tostring(err)
		end
	end
	return "undefined step"
end

local function featureFiles(args: { string }): { string }
	local found: { string } = {}
	for _, arg in args do
		if tooling.isDir(arg) then
			local names = {}
			for _, rel in tooling.walk(arg) do
				if tooling.endsWith(rel, ".feature") then
					table.insert(names, rel)
				end
			end
			table.sort(names)
			for _, rel in names do
				table.insert(found, `{arg}/{rel}`)
			end
		else
			table.insert(found, arg)
		end
	end
	return found
end

local function main(): number
	local args = {}
	for i = 2, #process.args do
		table.insert(args, process.args[i])
	end
	local scripts = string.match(process.args[1], "^(.*)/[^/]*$") or "."
	if #args == 0 then
		args = { `{scripts}/features` }
	end

	require("./features/steps/affected_steps")(features.step)
	require("./features/steps/lockfiles_steps")(features.step)
	require("./features/steps/windows_binary_steps")(features.step)

	local files = featureFiles(args)
	if #files == 0 then
		tooling.eprint(`no feature file found in {table.concat(args, ", ")}`)
		return 1
	end
	local scenarioCount, failed, emptyFiles = 0, 0, 0
	local stepCount = 0
	for _, file in files do
		local text = tooling.read(file)
		if text == nil then
			tooling.eprint(`cannot read {file}`)
			return 2
		end
		local featureName, background, scenarios = parseFeature(text)
		print(`Feature: {featureName}`)
		if #scenarios == 0 then
			emptyFiles += 1
			print(`  no scenario in {file}: FAILED`)
		end
		for _, scenario in scenarios do
			scenarioCount += 1
			local context: Context = {
				repo = tooling.mktemp("scripts-spec"),
				result = nil,
				deps = {},
				workspace = {},
				workspaceOrder = {},
				projects = {},
			}
			local problem: string? = nil
			if #scenario.steps == 0 then
				problem = `scenario has no steps (line {scenario.line})`
			end
			local steps: { Step } = {}
			for _, s in background do
				table.insert(steps, s)
			end
			for _, s in scenario.steps do
				table.insert(steps, s)
			end
			for _, step in (if problem then {} else steps) do
				stepCount += 1
				local err = runStep(context, step)
				if err then
					problem = `{step.keyword} {step.text} (line {step.line}): {err}`
					break
				end
			end
			tooling.rmrf(context.repo)
			if problem then
				failed += 1
				print(`  Scenario: {scenario.name} ... FAILED`)
				print(`    {problem}`)
			else
				print(`  Scenario: {scenario.name} ... passed`)
			end
		end
	end
	print(`{scenarioCount} scenarios ({scenarioCount - failed} passed, {failed} failed), {stepCount} steps run{if emptyFiles > 0 then `; {emptyFiles} feature file(s) with no scenario` else ""}`)
	return if failed + emptyFiles > 0 then 1 else 0
end

tooling.guard(main)

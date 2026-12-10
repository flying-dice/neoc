--!nonstrict
-- Collect, time and compare requirement-driven neoc and NeoCloud workloads.
--
--   scripts/lute.sh run crates/neocloud/benchmarks/features/bench.luau validate [--out DIR]
--   scripts/lute.sh run crates/neocloud/benchmarks/features/bench.luau run --suite S --out DIR [--rounds N] [--runner R]
--       [--baseline FILE] [--tolerance X] [--noise-floor-ms X] [-- spec runner args (neocloud-ui: pytest args)]
--   scripts/lute.sh run crates/neocloud/benchmarks/features/bench.luau compare --case C --out DIR [--rounds N]
--       [--neoc-bin P] [--resty-bin P] [-- args]
--
-- The acceptance tests this times are the spec's Luau suites (spec/run.luau): `run` starts the runner with `--receipts` and reads
-- each test's outcome and seconds from the file it writes after the verdict; `validate` reads the tests and the criteria they
-- encode from spec/items.luau (source: spec-items.luau beside this file). Only the console's Playwright lane
-- (`neocloud-ui`, spec/neocloud/ui) is still pytest: it runs under `python3` with feature_receipts.py, the plugin beside
-- this file, and is collected by reading its story markers. The requirements vault is read here, in Luau.
-- `process` shows a command's output when it ends rather than line by line (Lute's `process.run` does not stream).

local process_lib = require("@lute/process")
local pylib = require("../../../neoc/benchmarks/lib/pylib")
local ratio_lanes = require("./ratio_lanes")
local cli_cases = require("./cli_cases")

local HERE = pylib.dirname(pylib.resolve((debug.info(1, "s"))))
local REPO = pylib.parent(HERE, 4)
local SPEC = REPO .. "/spec"
local OPENRESTY = pylib.dirname(HERE) .. "/openresty"

local bench = {}

-- A lane is a selection of spec tests: `suite` is the spec runner's suite (`neoc` or `neocloud`), `entries` are exact test
-- ids (`<suite>/<file>::<name>`) or a whole spec file (`<suite>/<file>`), or with `all` every test of the suite less the
-- `exclude`d files. The `neocloud-ui` lane is the console's Playwright suite (spec/neocloud/ui, still pytest): it has no
-- spec-runner ids, runs under pytest and the feature_receipts.py plugin, and is collected by reading its story markers.
local LANES = {
	{
		"embedding",
		{
			suite = "neoc",
			entries = {
				"neoc/test_019_embed_the_runtime",
				"neoc/test_025_workers_inherit_permissions::a worker of an embedder is built with the embedders choices",
			},
		},
	},
	{ "neoc", { suite = "neoc", all = true } },
	{
		"neoc-host",
		{
			suite = "neoc",
			entries = {
				"neoc/test_002_decide_at_a_permission_prompt::the prompt names the module the call site and goes to stderr",
				"neoc/test_004_refuse_clearly_without_a_terminal::with no terminal an unallowed module does not wait for input",
				"neoc/test_013_build_a_native_module_with_cargo::a scaffolded crate builds with cargo build release and neoc runs it",
				"neoc/test_013_build_a_native_module_with_cargo::neoc module dependency is a relative path inside a checkout",
			},
		},
	},
	{ "neocloud-api", { suite = "neocloud", all = true, exclude = { "neocloud/test_001_bundled_offline" } } },
	{ "neocloud-ui", { pytest = { "neocloud/ui" } } },
	{ "neocloud-offline", { suite = "neocloud", entries = { "neocloud/test_001_bundled_offline" } } },
	{
		"neocloud-embedded",
		{
			suite = "neocloud",
			-- runs as an invocation of its own before the rest: the runner runs tests in registration order, and a startup test
			-- would warm the PostgreSQL cache this one checks is absent
			first = "neocloud/test_001_one_node::first start downloads the database server once",
			entries = {
				"neocloud/test_001_one_node::first start downloads the database server once",
				"neocloud/test_001_one_node::node answers on every surface within the start bounds",
				"neocloud/test_001_one_node::default listen address is loopback 8080",
				"neocloud/test_001_one_node::state survives a restart",
				"neocloud/test_001_one_node::a setting is a flag or an environment variable and empty means unset",
				"neocloud/test_001_one_node::an empty numeric setting means unset",
				"neocloud/test_001_one_node::a node stops on a signal and stops its database [15]",
				"neocloud/test_001_one_node::a node stops on a signal and stops its database [2]",
				"neocloud/test_008_dev",
				"neocloud/test_015_add_from_releases::the token is encrypted even without a cluster key on a single node",
				"neocloud/test_025_vars_secrets::a single node with no cluster key makes one and encrypts",
				"neocloud/test_037_health_and_auth::a loopback node does not warn",
			},
		},
	},
}
local SUITE_PATHS = {}
for _, entry in LANES do
	SUITE_PATHS[entry[1]] = entry[2]
end
local FEATURES = HERE .. "/features.json"
local SCHEMA = 1
-- Gherkin features written next to a README, one runner per surface: neoc's on cucumber-rs, NeoCloud's (API and console) on
-- Karate (crates/neocloud/features/run.sh)
local GHERKIN = {
	-- Story neoc/044 owns the contributor walkthrough in both runtimes.
	neoc = {
		REPO .. "/crates/neoc/features",
		REPO .. "/crates/neoc/contributor-template",
		REPO .. "/crates/neocloud/contributor-template",
	},
	neocloud = { REPO .. "/crates/neocloud/console/features", REPO .. "/crates/neocloud/features" },
}
bench.LANES = LANES
bench.GHERKIN = GHERKIN

-- Python's repr of a str and of a list of str, for messages.
local function str_repr(s: string): string
	if string.find(s, "'", 1, true) and not string.find(s, '"', 1, true) then
		return '"' .. s .. '"'
	end
	return "'" .. string.gsub(s, "'", "\\'") .. "'"
end

local function list_repr(items): string
	local parts = {}
	for _, item in items do
		table.insert(parts, str_repr(item))
	end
	return "[" .. table.concat(parts, ", ") .. "]"
end

local function environ()
	return table.clone(process_lib.env)
end

local function read(path)
	return pylib.readJson(path)
end

local function write(path, value)
	pylib.write(path, pylib.dumps(value, { indent = 2, asciiOnly = false }) .. "\n")
end
bench.read = read
bench.write = write

local function replace_plain(text: string, find: string, replacement: string): string
	if find == "" then
		return text
	end
	local out = {}
	local start = 1
	while true do
		local a, b = string.find(text, find, start, true)
		if not a then
			table.insert(out, string.sub(text, start))
			break
		end
		table.insert(out, string.sub(text, start, a - 1))
		table.insert(out, replacement)
		start = b + 1
	end
	return table.concat(out)
end

--- Runs `command` in `cwd` with `environment`, keeps its combined output in `log` (the GitHub token redacted) and
--- returns its exit code. With `stream` false the output is not printed.
function bench.process(command, cwd, environment, log, stream)
	if stream == nil then
		stream = true
	end
	local token = environment.GITHUB_TOKEN
	pylib.write(log, "")
	print("$ " .. table.concat(command, " "))
	local argv = { "sh", "-c", 'exec "$@" 2>&1', "sh" }
	for _, part in command do
		table.insert(argv, part)
	end
	local result = pylib.run(argv, { cwd = cwd, env = environment, replaceEnv = true })
	local text = result.stdout
	if token and token ~= "" then
		text = replace_plain(text, token, "[redacted]")
	end
	if stream and text ~= "" then
		-- Lute has no `io`: `print` adds the final newline back.
		print((string.gsub(text, "\n$", "")))
	end
	pylib.write(log, text)
	return result.code
end
local process = bench.process

local function strip_separator(args)
	if args[1] == "--" then
		local rest = {}
		for i = 2, #args do
			table.insert(rest, args[i])
		end
		return rest
	end
	return args
end

--- The spec's Python: its version and platform, as `platform.python_version()` and `platform.platform()` give them.
local function python_facts()
	local result = pylib.run({
		"python3",
		"-c",
		"import platform; print(platform.python_version()); print(platform.platform())",
	})
	if result.code ~= 0 then
		error("python3 is needed for the spec's pytest suites: " .. result.stderr, 0)
	end
	local lines = pylib.splitlines(result.stdout)
	return lines[1], lines[2]
end

local function uname(flag: string): string
	return pylib.strip(pylib.run({ "uname", flag }).stdout)
end

--- The pytest command of a pytest lane (only `neocloud-ui` is one) or, with no lane, of the whole spec.
function bench.pytest_command(suite, extra, collect)
	local paths = { "neoc", "neocloud" }
	if suite then
		paths = SUITE_PATHS[suite].pytest
		if paths == nil then
			error(`{suite} runs under the Luau spec runner, not pytest`, 0)
		end
	end
	local command = { "python3", "-B", "-m", "pytest", "-p", "feature_receipts", "-p", "no:cacheprovider", "-q" }
	for _, path in paths do
		table.insert(command, path)
	end
	if collect then
		table.insert(command, "--collect-only")
	end
	for _, option in extra do
		table.insert(command, option)
	end
	return command
end

function bench.pytest_run(out, suite, extra, collect)
	pylib.mkdirs(out)
	local env = environ()
	if suite ~= "neocloud-embedded" then
		env.GITHUB_TOKEN = nil
	end
	env.NEOC_FEATURE_RECEIPTS = out
	local existing = env.PYTHONPATH
	env.PYTHONPATH = if existing and existing ~= "" then HERE .. ":" .. existing else HERE
	local command = bench.pytest_command(suite, extra, collect)
	local isolated_home = nil
	if suite == "neocloud-embedded" then
		isolated_home = pylib.mkdtemp("neocloud-embedded-")
		env.HOME = isolated_home
		env.NEOC_FEATURE_EMBEDDED_HOME_ISOLATED = "1"
	end
	local ok, code = pcall(process, command, SPEC, env, out .. "/pytest.log", not collect)
	if isolated_home then
		pylib.rmtree(isolated_home)
	end
	if not ok then
		error(code, 0)
	end
	local path = out .. "/selection.json"
	return code, if pylib.exists(path) then read(path) else nil
end

local function trim(s: string): string
	return pylib.strip(s)
end

--- The scenarios of Gherkin feature files as collected items, the way pytest's story markers give them.
---
--- A feature is one story: its `@story-<id>` tag, and a link to the story file in its description. Each scenario
--- carries the criteria it checks as `@ac-<n>` (the feature's story) or `@ac-<id>-<n>` (another story it also
--- covers); a Rule's tags apply to its scenarios. Karate fails a scenario on a step it cannot run, so a scenario here is a spec.
function bench.gherkin_items(project, folders)
	local items = {}
	for _, folder in folders do
		for _, file in pylib.glob(folder, "*.feature") do
			local path = folder .. "/" .. file
			local name = string.sub(path, #REPO + 2)
			local story = nil
			local link = false
			local feature_tags, rule_tags, pending = {}, {}, {}
			local seen = {}
			local number = 0
			for _, raw in pylib.splitlines(pylib.read(path)) do
				number += 1
				local line = trim(raw)
				if string.sub(line, 1, 1) == "@" then
					for tag in string.gmatch(line, "%S+") do
						table.insert(pending, tag)
					end
				elseif pylib.startsWith(line, "Feature:") then
					feature_tags, pending = pending, {}
					local found = {}
					for _, tag in feature_tags do
						if pylib.startsWith(tag, "@story-") then
							table.insert(found, string.sub(tag, #"@story-" + 1))
						end
					end
					if #found ~= 1 or not string.match(found[1], "^%d%d%d$") then
						error(`{name}: a feature is one story: give it exactly one @story-<id> tag`, 0)
					end
					story = found[1]
				elseif pylib.startsWith(line, "Rule:") then
					rule_tags, pending = pending, {}
				elseif
					pylib.startsWith(line, "Scenario:")
					or pylib.startsWith(line, "Scenario Outline:")
					or pylib.startsWith(line, "Example:")
				then
					local title = trim(string.match(line, "^[^:]*:(.*)$"))
					local tags = {}
					for _, list in { feature_tags, rule_tags, pending } do
						for _, tag in list do
							table.insert(tags, tag)
						end
					end
					pending = {}
					local refs, ordered = {}, {}
					for _, tag in tags do
						local other, n = string.match(tag, "^@ac%-(%d%d%d)%-(%d+)$")
						if not other then
							other, n = nil, string.match(tag, "^@ac%-(%d+)$")
						end
						if n then
							local ref = `{project}/{other or story}/{math.floor(tonumber(n))}`
							if not refs[ref] then
								refs[ref] = true
								table.insert(ordered, ref)
							end
						end
					end
					if #ordered == 0 then
						error(`{name}:{number}: scenario {str_repr(title)} names no criterion (@ac-<n>)`, 0)
					end
					if seen[title] then
						error(`{name}:{number}: duplicate scenario {str_repr(title)}`, 0)
					end
					seen[title] = true
					table.sort(ordered)
					table.insert(items, { nodeid = `{name}::{title}`, criteria = ordered })
				elseif story and not link and string.find(line, `stories/{story}-`, 1, true) and pylib.endsWith(line, ".md)") then
					local file_name = string.sub(string.match(line, "([^/]*)$"), 1, -2)
					link = pylib.isFile(`{REPO}/crates/{project}/requirements/stories/{file_name}`)
					if not link then
						error(`{name}:{number}: the story link points to no story file`, 0)
					end
				end
			end
			if story == nil or not link then
				error(`{name}: needs a Feature and a link to its story in the description`, 0)
			end
		end
	end
	return items
end

local function criterion_id(ref)
	return `{ref[1]}/{ref[2]}/{pylib.numberRepr(ref[3])}`
end
bench.criterion_id = criterion_id

local function criterion_ref(text)
	local parts = pylib.split(text, "/")
	return pylib.array({ parts[1], parts[2], tonumber(parts[3]) })
end

--- Keys of a table or the elements of an array, as a sorted list of strings.
local function key_set(value)
	local set = {}
	if #value > 0 then
		for _, item in value do
			set[item] = true
		end
	else
		for key in value do
			set[key] = true
		end
	end
	return set
end

local function verify_keys(description, expected, actual)
	local e, a = key_set(expected), key_set(actual)
	local missing, extra = {}, {}
	for key in e do
		if not a[key] then
			table.insert(missing, key)
		end
	end
	for key in a do
		if not e[key] then
			table.insert(extra, key)
		end
	end
	table.sort(missing)
	table.sort(extra)
	if #missing > 0 or #extra > 0 then
		error(`{description}: missing {list_repr(missing)}, unexpected {list_repr(extra)}`, 0)
	end
end
bench.verify_keys = verify_keys

-- ---------------------------------------------------------------------------------------------------------------
-- The requirements vault (spec/harness/traceability.py's Story)

local function load_story(project: string, path: string)
	local text = pylib.read(path)
	local lines = pylib.splitlines(text)
	local title = nil
	for _, line in lines do
		local found = string.match(line, "^# (.+)$")
		if found then
			title = trim(found)
			break
		end
	end
	local status = ""
	for _, line in lines do
		local found = string.match(line, "^%*%*Status today:%*%*%s*(.+)$")
		if found then
			status = trim(found)
			break
		end
	end
	local criteria = {}
	local start = nil
	for index, line in lines do
		if string.match(line, "^## Acceptance criteria%s*$") then
			start = index + 1
			break
		end
	end
	if start then
		local body, closed = {}, false
		for index = start, #lines do
			local line = lines[index]
			if pylib.startsWith(line, "**Status today") or pylib.startsWith(line, "## ") then
				closed = true
				break
			end
			table.insert(body, line)
		end
		if closed then
			for _, line in body do
				if string.sub(line, 1, 2) == "- " then
					table.insert(criteria, trim(string.sub(line, 3)))
				elseif string.sub(line, 1, 2) == "  " and #criteria > 0 and trim(line) ~= "" then
					criteria[#criteria] ..= " " .. trim(line)
				end
			end
		end
	end
	return {
		project = project,
		sid = string.sub(pylib.basename(path), 1, 3),
		path = path,
		name = pylib.basename(path),
		title = title or pylib.stem(path),
		criteria = criteria,
		status = status,
	}
end

local function vault(project: string): string
	return `{REPO}/crates/{project}/requirements`
end

local function all_stories(project: string)
	local stories = {}
	local directory = vault(project) .. "/stories"
	for _, name in pylib.listdir(directory) do
		if string.match(name, "^%d%d%d%-.*%.md$") then
			local sid = string.sub(name, 1, 3)
			local first = pylib.glob(directory, sid .. "-*.md")[1]
			table.insert(stories, load_story(project, directory .. "/" .. first))
		end
	end
	return stories
end
bench.all_stories = all_stories

local function build_inventory(manifest, selection)
	local stories = {}
	local story_order = {}
	local criteria = {}
	local by_test = {}
	for _, item in selection.items do
		local refs = {}
		for _, ref in item.criteria do
			refs[criterion_id(ref)] = true
		end
		by_test[item.nodeid] = refs
		for _, ref in item.criteria do
			local id = criterion_id(ref)
			criteria[id] = criteria[id] or pylib.array({})
			table.insert(criteria[id], item.nodeid)
		end
	end
	-- a node can list a criterion twice; Python's set collapsed it but the append above ran once per set member
	for id, nodes in criteria do
		local seen, unique = {}, pylib.array({})
		for _, node in nodes do
			if not seen[node] then
				seen[node] = true
				table.insert(unique, node)
			end
		end
		criteria[id] = unique
	end
	for _, project in { "neoc", "neocloud" } do
		local product_stories = all_stories(project)
		local index = pylib.read(vault(project) .. "/index.md")
		local indexed = {}
		for name in string.gmatch(index, "%]%(stories/(%d%d%d%-[^)]+%.md)%)") do
			table.insert(indexed, name)
		end
		local names, sids = {}, {}
		for _, story in product_stories do
			table.insert(names, story.name)
			table.insert(sids, story.sid)
		end
		verify_keys(`{project} requirements index`, names, indexed)
		verify_keys(`{project} story inventory`, sids, manifest.stories[project])
		for _, story in product_stories do
			local path = string.sub(story.path, #REPO + 2)
			local key = `{project}/{story.sid}`
			local acs = pylib.array({})
			for number, text in story.criteria do
				local ref = `{key}/{number}`
				table.insert(
					acs,
					pylib.ordered({
						id = ref,
						text = text,
						tests = criteria[ref] or pylib.array({}),
						gap = manifest.gaps[ref] or pylib.null,
						spec_scope = manifest.partial_specs[ref] or pylib.null,
					}, { "id", "text", "tests", "gap", "spec_scope" })
				)
			end
			stories[key] = pylib.ordered({
				title = story.title,
				requirement = path,
				vault_status = story.status,
				comparison_scope = manifest.stories[project][story.sid],
				criteria = acs,
			}, { "title", "requirement", "vault_status", "comparison_scope", "criteria" })
			table.insert(story_order, key)
		end
	end
	pylib.ordered(stories, story_order)
	local all_criteria = {}
	for _, story in stories do
		for _, ac in story.criteria do
			all_criteria[ac.id] = ac
		end
	end
	local unknown = {}
	for id in criteria do
		if not all_criteria[id] then
			table.insert(unknown, id)
		end
	end
	if #unknown > 0 then
		table.sort(unknown)
		error("Collection has unknown criteria: " .. table.concat(unknown, ", "), 0)
	end
	for ref in manifest.partial_specs do
		if not criteria[ref] then
			error("Partial spec entries must refer to a collected criterion", 0)
		end
	end
	local without_tests = {}
	for ref, ac in all_criteria do
		if #ac.tests == 0 then
			table.insert(without_tests, ref)
		end
	end
	verify_keys("Criteria without a collected spec", without_tests, manifest.gaps)
	local kinds = { "external-release-workflow", "external-release-assets", "documentation", "paired-reference-lane" }
	for _, ref in pylib.keys(manifest.gaps) do
		local gap = manifest.gaps[ref]
		local reason = pylib.get(gap, "reason")
		if not table.find(kinds, gap.kind) or not reason or reason == "" then
			error(`{ref}: missing coverage classification or reason`, 0)
		end
		local related = pylib.get(gap, "related_spec")
		if related and not by_test[related] then
			error(`{ref}: related test was not collected`, 0)
		end
		local document = pylib.get(gap, "document")
		if document and not pylib.isFile(REPO .. "/" .. document) then
			error(`{ref}: coverage note points to a missing document`, 0)
		end
	end

	local offered = pylib.read(REPO .. "/crates/neocloud/crates/domain/src/apis.rs")
	local registered = {}
	for module in string.gmatch(offered, '%f[%w_]module%("(neocloud:[^"]+)"') do
		table.insert(registered, module)
	end
	verify_keys("NeoCloud platform module inventory", registered, manifest.platform_modules)
	for _, module in pylib.keys(manifest.platform_modules) do
		local detail = manifest.platform_modules[module]
		if next(detail.tests) == nil then
			error(`{module} has no platform test`, 0)
		end
		for _, nodeid in pylib.keys(detail.tests) do
			local ref = detail.tests[nodeid]
			if not (by_test[nodeid] and by_test[nodeid][ref]) then
				error(`{module}: {nodeid} does not cover {ref}`, 0)
			end
		end
		local unknown_comparisons = {}
		for _, name in detail.comparisons do
			if manifest.comparisons[name] == nil then
				table.insert(unknown_comparisons, name)
			end
		end
		if #unknown_comparisons > 0 then
			table.sort(unknown_comparisons)
			error(`{module}: unknown comparisons {list_repr(unknown_comparisons)}`, 0)
		end
	end

	for _, name in pylib.keys(manifest.comparisons) do
		local detail = manifest.comparisons[name]
		local bad = #detail.criteria == 0
		for _, ref in detail.criteria do
			if not all_criteria[ref] then
				bad = true
			end
		end
		if bad then
			error(`{name}: comparison must cite existing criteria`, 0)
		end
		for _, path in detail.fixtures do
			if not pylib.isFile(REPO .. "/" .. path) then
				error(`{name}: missing comparison fixture {path}`, 0)
			end
		end
	end
	local paired, paired_set = {}, {}
	for _, item in manifest.comparisons do
		for _, ref in item.criteria do
			local story_id = string.match(ref, "^(.*)/[^/]*$")
			if not paired_set[story_id] then
				paired_set[story_id] = true
				table.insert(paired, story_id)
			end
		end
	end
	local paired_stories = {}
	for story_id, detail in stories do
		if detail.comparison_scope.kind == "paired" then
			table.insert(paired_stories, story_id)
		end
	end
	verify_keys("Stories with paired cases", paired, paired_stories)
	for _, story_id in story_order do
		local kind = stories[story_id].comparison_scope.kind
		if kind ~= "paired" and kind ~= "analogue" and kind ~= "product-only" then
			error(`{story_id}: invalid comparison classification`, 0)
		end
	end
	return pylib.ordered({
		schema = SCHEMA,
		stories = stories,
		platform_modules = manifest.platform_modules,
		comparisons = manifest.comparisons,
	}, { "schema", "stories", "platform_modules", "comparisons" })
end
bench.build_inventory = build_inventory

function bench.verify_evidence(references)
	for _, file in pylib.glob(references, "*.source.json") do
		local lane = string.sub(file, 1, -#".source.json" - 1)
		local source = read(references .. "/" .. file)
		local files = { { lane .. ".json", source.snapshot_sha256 } }
		if lane ~= "modules" then
			table.insert(files, { lane .. ".raw.json.gz", source.raw_sha256 })
		end
		for _, entry in files do
			local path = references .. "/" .. entry[1]
			if not pylib.isFile(path) or pylib.sha256File(path) ~= entry[2] then
				error(`{entry[1]} does not match its GitHub evidence receipt`, 0)
			end
		end
	end
end

local function csv_field(value): string
	if value == nil or value == pylib.null then
		return ""
	end
	local text = if type(value) == "number" then pylib.numberRepr(value) else tostring(value)
	if string.find(text, '[,"\r\n]') then
		return '"' .. string.gsub(text, '"', '""') .. '"'
	end
	return text
end

local function csv_row(fields): string
	local parts = {}
	for i = 1, fields.n do
		table.insert(parts, csv_field(fields[i]))
	end
	return table.concat(parts, ",") .. "\n"
end

local function sorted_unique(values)
	local seen, result = {}, {}
	for _, value in values do
		if not seen[value] then
			seen[value] = true
			table.insert(result, value)
		end
	end
	table.sort(result)
	return result
end

function bench.validate(out, manifest)
	pylib.mkdirs(out)
	local selection = { items = {} }
	for _, suite in { "neoc", "neocloud" } do
		for _, item in bench.spec_items(suite) do
			table.insert(selection.items, item)
		end
	end
	for _, item in bench.ui_items() do
		table.insert(selection.items, item)
	end
	for _, project in { "neoc", "neocloud" } do
		for _, item in bench.gherkin_items(project, GHERKIN[project]) do
			local refs = pylib.array({})
			for _, c in item.criteria do
				table.insert(refs, criterion_ref(c))
			end
			table.insert(selection.items, { nodeid = item.nodeid, criteria = refs })
		end
	end
	local inventory = build_inventory(manifest, selection)
	write(out .. "/inventory.json", inventory)
	local pairs_by_criterion = {}
	for _, case in pylib.keys(inventory.comparisons) do
		for _, criterion in inventory.comparisons[case].criteria do
			pairs_by_criterion[criterion] = pairs_by_criterion[criterion] or {}
			table.insert(pairs_by_criterion[criterion], case)
		end
	end
	bench.verify_evidence(HERE .. "/references")
	local timings = {}
	for _, entry in LANES do
		local lane = entry[1]
		local reference = HERE .. "/references/" .. lane .. ".json"
		if pylib.isFile(reference) then
			local tests = read(reference).tests
			for _, node in pylib.keys(tests) do
				local test = tests[node]
				if test.outcome == "PASSED" and not pylib.isNull(test.median_call_ns) then
					for _, ref in test.criteria do
						local id = criterion_id(ref)
						timings[id] = timings[id] or {}
						table.insert(timings[id], { lane, node })
					end
				end
			end
		end
	end
	local rows = {
		csv_row({
			n = 12,
			"criterion",
			"story",
			"requirement",
			"acceptance criterion",
			"collected specs",
			"specs with accepted GitHub timings",
			"specs without accepted timings",
			"reference lanes",
			"OpenResty workload IDs",
			"comparison scope",
			"known coverage limits",
			"external evidence",
		}),
	}
	local criteria_count = 0
	for _, key in pylib.keys(inventory.stories) do
		local story = inventory.stories[key]
		for _, ac in story.criteria do
			criteria_count += 1
			local samples = {}
			local in_tests = {}
			for _, test in ac.tests do
				in_tests[test] = true
			end
			for _, sample in timings[ac.id] or {} do
				if in_tests[sample[2]] then
					table.insert(samples, sample)
				end
			end
			local timed, lanes = {}, {}
			local timed_count = 0
			for _, sample in samples do
				if not timed[sample[2]] then
					timed[sample[2]] = true
					timed_count += 1
				end
				table.insert(lanes, sample[1])
			end
			local untimed = {}
			for _, test in ac.tests do
				if not timed[test] then
					table.insert(untimed, test)
				end
			end
			local gap = if pylib.isNull(ac.gap) then {} else ac.gap
			local reason = pylib.get(gap, "reason")
			if reason == nil or reason == "" then
				reason = pylib.get(ac, "spec_scope")
			end
			table.insert(
				rows,
				csv_row({
					n = 12,
					ac.id,
					story.title,
					story.requirement,
					ac.text,
					table.concat(ac.tests, "\n"),
					timed_count,
					table.concat(untimed, "\n"),
					table.concat(sorted_unique(lanes), ", "),
					table.concat(pairs_by_criterion[ac.id] or {}, ", "),
					story.comparison_scope.scope,
					reason,
					pylib.get(gap, "external_evidence"),
				})
			)
		end
	end
	pylib.write(out .. "/coverage.csv", table.concat(rows))
	local gaps = 0
	for _ in manifest.gaps do
		gaps += 1
	end
	local modules = 0
	for _ in inventory.platform_modules do
		modules += 1
	end
	local story_count = 0
	for _ in inventory.stories do
		story_count += 1
	end
	print(
		`Validated {story_count} stories, {criteria_count} criteria, {modules} platform modules and {#selection.items} collected tests with {gaps} documented coverage gaps.`
	)
	return inventory
end

-- ---------------------------------------------------------------------------------------------------------------
-- The spec runner (spec/run.luau) and its receipts

local SPEC_ROOT = pylib.env("BENCH_SPEC_ROOT") or REPO

local function lute_run(script: string, args, cwd: string, env, log: string?)
	local command = { process_lib.execPath(), "run", script }
	for _, a in args do
		table.insert(command, a)
	end
	return command
end

--- The tests of a spec suite and the criteria each encodes ({ id, criteria } in registration order), read by
--- spec-items.luau (beside this file) without running any. spec/harness/proc.luau finds the repository from the entry
--- script's folder, so the script runs from a scratch root that holds a copy of spec/ with the script beside run.luau and
--- links to the repository's other folders; nothing in the checkout is written.
function bench.spec_items(suite: string)
	local script = HERE .. "/spec-items.luau"
	local root = pylib.mkdtemp("neoc-spec-items-")
	local ok, result = pcall(function()
		local copied = pylib.run({ "cp", "-R", SPEC_ROOT .. "/spec", root .. "/spec" })
		if copied.code ~= 0 then
			error(`could not copy spec/: {copied.stderr}`, 0)
		end
		-- a copied `spec/items.luau` may be a link; remove whatever is there and write a fresh file, never through a link
		pylib.run({ "rm", "-f", root .. "/spec/items.luau" })
		if pylib.run({ "test", "-e", root .. "/spec/items.luau" }).code == 0 or pylib.run({ "test", "-L", root .. "/spec/items.luau" }).code == 0 then
			error("could not clear spec/items.luau in the scratch root", 0)
		end
		pylib.write(root .. "/spec/items.luau", pylib.read(script))
		for _, name in { "crates", "scripts", "examples", "tooling" } do
			if pylib.exists(SPEC_ROOT .. "/" .. name) then
				local linked = pylib.run({ "ln", "-s", SPEC_ROOT .. "/" .. name, root .. "/" .. name })
				if linked.code ~= 0 then
					error(`could not link {name}: {linked.stderr}`, 0)
				end
			end
		end
		return pylib.run(lute_run(root .. "/spec/items.luau", { suite }), { cwd = root })
	end)
	-- `rm -rf` removes the links themselves; a recursive delete in Luau would follow them into the checkout
	pylib.run({ "rm", "-rf", root })
	if not ok then
		error(result, 0)
	end
	if result.code ~= 0 then
		error(`Spec collection failed for {suite} ({result.code}): {string.sub(result.stdout .. result.stderr, 1, 600)}`, 0)
	end
	local items = {}
	for _, item in pylib.loads(result.stdout).items do
		local criteria = pylib.array()
		for _, ref in item.criteria do
			table.insert(criteria, pylib.array({ ref[1], ref[2], ref[3] }))
		end
		table.insert(items, { nodeid = item.id, criteria = criteria })
	end
	return items
end

--- A lane's selected tests, in the suite's registration order.
function bench.lane_items(lane: string)
	local spec = SUITE_PATHS[lane]
	local items = bench.spec_items(spec.suite)
	local selected = {}
	local function in_file(id: string, prefix: string): boolean
		return string.sub(id, 1, #prefix + 2) == prefix .. "::"
	end
	for _, item in items do
		local keep = false
		if spec.all then
			keep = true
			for _, file in spec.exclude or {} do
				if in_file(item.nodeid, file) then
					keep = false
				end
			end
		else
			for _, entry in spec.entries do
				if item.nodeid == entry or in_file(item.nodeid, entry) then
					keep = true
				end
			end
		end
		if keep then
			table.insert(selected, item)
		end
	end
	if not spec.all then
		for _, entry in spec.entries do
			local found = false
			for _, item in selected do
				if item.nodeid == entry or string.sub(item.nodeid, 1, #entry + 2) == entry .. "::" then
					found = true
				end
			end
			if not found then
				error(`{lane}: {entry} names no spec test`, 0)
			end
		end
	end
	return selected
end

--- The runner options a caller may forward (each takes a value). `--receipts` and `--ids-file` are the benchmark's own and
--- reserved: so is every option that changes what runs (`--id`, `--file`, `--list`, `--spec-report`).
local RUNNER_OPTIONS = { ["--target"] = true, ["--image-tag"] = true, ["--neoc-image"] = true, ["--neocloud-image"] = true, ["--native-builder-image"] = true }

--- Splits what follows `--` into forwarded runner options (as `{ name, value }` pairs) and filter texts.
function bench.runner_options(extra)
	local options, filters = {}, {}
	local index = 1
	while index <= #extra do
		local argument = extra[index]
		if string.sub(argument, 1, 2) == "--" then
			local name, value = string.match(argument, "^(%-%-[^=]+)=(.*)$")
			name = name or argument
			if not RUNNER_OPTIONS[name] then
				error(`{name} is not a spec runner option the benchmark forwards (it forwards {table.concat(pylib.sortedKeys(RUNNER_OPTIONS), ", ")})`, 0)
			end
			if value == nil then
				index += 1
				value = extra[index]
				if value == nil then
					error(`{name} needs a value`, 0)
				end
			end
			table.insert(options, { name, value })
		else
			table.insert(filters, argument)
		end
		index += 1
	end
	return options, filters
end

local function run_stage(out: string, number: number, suite: string, ids, options, env)
	local ids_file = `{out}/stage-{number}.ids.txt`
	local receipts_file = `{out}/receipts-{number}.json`
	pylib.write(ids_file, table.concat(ids, "\n") .. "\n")
	local args = { suite, "--receipts", receipts_file, "--ids-file", ids_file }
	for _, option in options do
		table.insert(args, option[1])
		table.insert(args, option[2])
	end
	local code = process(lute_run(SPEC_ROOT .. "/spec/run.luau", args), SPEC_ROOT, env, `{out}/spec-{number}.log`, true)
	if not pylib.isFile(receipts_file) then
		return code, nil
	end
	local receipts = read(receipts_file)
	if receipts.complete ~= true then
		return code, nil
	end
	return code, receipts
end

--- Runs a spec lane under the Luau runner (in two invocations for a lane with a `first` test); returns the runner's exit
--- code and the selection ({ target, items }): every test the benchmark asked for, whether or not it has a receipt, so a
--- test that never reported fails the round. The merged receipts are `<out>/receipts.json`, the requested ids `<out>/ids.txt`.
--- `extra` are forwarded runner options (`--target docker`, see RUNNER_OPTIONS) and filter texts.
function bench.spec_run(out: string, lane: string, extra)
	pylib.mkdirs(out)
	local spec = SUITE_PATHS[lane]
	local options, filters = bench.runner_options(extra)
	local items = bench.lane_items(lane)
	-- a filter narrows the lane to the tests whose `<file>::<name>` contains it (the runner would add filters to
	-- --ids-file, not narrow it)
	if #filters > 0 then
		local narrowed = {}
		for _, item in items do
			for _, filter in filters do
				if string.find(item.nodeid, filter, 1, true) then
					table.insert(narrowed, item)
					break
				end
			end
		end
		items = narrowed
	end
	if #items == 0 then
		error(`No feature tests selected for {lane}`, 0)
	end
	local ids, first, rest = {}, {}, {}
	for _, item in items do
		table.insert(ids, item.nodeid)
		table.insert(if item.nodeid == spec.first then first else rest, item.nodeid)
	end
	pylib.write(out .. "/ids.txt", table.concat(ids, "\n") .. "\n")
	local stages = if #first > 0 and #rest > 0 then { first, rest } else { ids }
	local env = environ()
	if lane ~= "neocloud-embedded" then
		env.GITHUB_TOKEN = nil
	end
	local isolated_home = nil
	if lane == "neocloud-embedded" then
		isolated_home = pylib.mkdtemp("neocloud-embedded-")
		env.HOME = isolated_home
		env.NEOC_FEATURE_EMBEDDED_HOME_ISOLATED = "1"
	end
	local code = 0
	local merged = nil
	local ok, failure = pcall(function()
		for number, stage in stages do
			local stage_code, receipts = run_stage(out, number, spec.suite, stage, options, env)
			if stage_code ~= 0 and code == 0 then
				code = stage_code
			end
			if receipts == nil then
				merged = nil
				return
			end
			if merged == nil then
				merged = { suite = receipts.suite, target = receipts.target, exit = 0, complete = true, passed = 0, failed = 0, skipped = 0, tests = pylib.array() }
			end
			merged.passed += receipts.passed
			merged.failed += receipts.failed
			merged.skipped += receipts.skipped
			if receipts.exit ~= 0 then
				merged.exit = receipts.exit
			end
			for _, test in receipts.tests do
				table.insert(merged.tests, test)
			end
		end
	end)
	if isolated_home then
		pylib.rmtree(isolated_home)
	end
	if not ok then
		error(failure, 0)
	end
	local log = {}
	for number in stages do
		table.insert(log, pylib.read(`{out}/spec-{number}.log`))
	end
	pylib.write(out .. "/spec.log", table.concat(log))
	if merged == nil then
		return code, nil
	end
	write(out .. "/receipts.json", pylib.ordered(merged, { "suite", "target", "exit", "complete", "passed", "failed", "skipped", "tests" }))
	return code, { target = merged.target, items = items }
end

local OUTCOMES = { passed = "PASSED", failed = "FAILED", skipped = "SKIPPED" }

--- The per-test records of one round from the runner's receipts, as `summarize` makes them from pytest's.
function bench.summarize_spec(selection, out)
	local receipts = read(out .. "/receipts.json")
	if receipts.complete ~= true or receipts.exit ~= 0 then
		error(`The spec run did not complete cleanly (exit {receipts.exit})`, 0)
	end
	local selected, order = {}, {}
	for _, item in selection.items do
		if selected[item.nodeid] == nil then
			table.insert(order, item.nodeid)
		end
		selected[item.nodeid] = item.criteria
	end
	if #order == 0 then
		error("No feature tests selected", 0)
	end
	local observed = {}
	for _, test in receipts.tests do
		if observed[test.id] ~= nil then
			error(`Duplicate receipt for {test.id}`, 0)
		end
		observed[test.id] = test
	end
	verify_keys("Feature receipts", order, observed)
	local records = {}
	for _, nodeid in order do
		local test = observed[nodeid]
		local outcome = OUTCOMES[test.outcome]
		if outcome == nil then
			error(`Unknown outcome {test.outcome} for {nodeid}`, 0)
		end
		records[nodeid] = pylib.ordered({
			criteria = selected[nodeid],
			outcome = outcome,
			call_ns = if outcome == "PASSED" then pylib.roundInt(test.seconds * 1e9) else pylib.null,
		}, { "criteria", "outcome", "call_ns" })
	end
	return pylib.ordered(records, order)
end

--- The console's pytest tests as collected items, read from their story markers (no Python needed to collect them):
--- `@pytest.mark.story("<project>", "<story id>", ac=<n or (n, m)>)` above a `def test_...`.
function bench.ui_items()
	local items = {}
	local folder = SPEC .. "/neocloud/ui"
	for _, file in pylib.glob(folder, "test_*.py") do
		local pending = {}
		local constant = nil -- STORY = "012" at the top of a file stands for the story id in its markers
		for _, line in pylib.splitlines(pylib.read(folder .. "/" .. file)) do
			constant = string.match(line, '^STORY = "(%d+)"') or constant
			local project, story, ac = string.match(line, '^@pytest%.mark%.story%("([%w_]+)",%s*"(%d+)",%s*ac=([%d,%s%(%)]+)%)')
			if not project then
				project, ac = string.match(line, '^@pytest%.mark%.story%("([%w_]+)",%s*STORY,%s*ac=([%d,%s%(%)]+)%)')
				story = constant
			end
			if project then
				for number in string.gmatch(ac, "%d+") do
					table.insert(pending, pylib.array({ project, story, tonumber(number) }))
				end
			else
				local name = string.match(line, "^def (test_[%w_]+)%(")
				if name then
					table.insert(items, { nodeid = `neocloud/ui/{file}::{name}`, criteria = pylib.array(pending) })
					pending = {}
				end
			end
		end
	end
	return items
end

local function phases(path)
	local rows = {}
	for _, line in pylib.splitlines(pylib.read(path)) do
		local row = pylib.loads(line)
		local nodeid, phase = row.nodeid, row.phase
		rows[nodeid] = rows[nodeid] or {}
		if rows[nodeid][phase] ~= nil then
			error(`Duplicate {phase} receipt for {nodeid}`, 0)
		end
		rows[nodeid][phase] = row
	end
	return rows
end

function bench.summarize(selection, out)
	local selected, order = {}, {}
	for _, item in selection.items do
		if selected[item.nodeid] == nil then
			table.insert(order, item.nodeid)
		end
		selected[item.nodeid] = item.criteria
	end
	local observed = phases(out .. "/receipts.jsonl")
	if #order == 0 then
		error("No feature tests selected", 0)
	end
	verify_keys("Feature receipts", order, observed)
	local records = {}
	for _, nodeid in order do
		local criteria = selected[nodeid]
		local received = observed[nodeid]
		local setup, teardown, call = received.setup, received.teardown, received.call
		if not setup or not teardown or (setup.outcome == "PASSED" and call == nil) then
			error(`Incomplete execution phases for {nodeid}`, 0)
		end
		local expected_phases = { "setup", "teardown" }
		if setup.outcome == "PASSED" then
			table.insert(expected_phases, "call")
		end
		verify_keys(`Execution phases for {nodeid}`, expected_phases, received)
		local outcome = (call or setup).outcome
		if teardown.outcome ~= "PASSED" then
			outcome = teardown.outcome
		end
		records[nodeid] = pylib.ordered({
			criteria = criteria,
			outcome = outcome,
			call_ns = if call then call.duration_ns else pylib.null,
		}, { "criteria", "outcome", "call_ns" })
	end
	return pylib.ordered(records, order)
end

function bench.aggregate(runs, configuration)
	for _, run in runs do
		verify_keys("Repeated feature selection", runs[1], run)
	end
	local tests, test_order = {}, {}
	local outcomes_count, outcomes_order = {}, {}
	for _, nodeid in pylib.keys(runs[1]) do
		local first = runs[1][nodeid]
		local records = {}
		for _, run in runs do
			table.insert(records, run[nodeid])
		end
		for _, record in records do
			if not pylib.equal(record.criteria, first.criteria) then
				error(`Requirement mapping changed between rounds: {nodeid}`, 0)
			end
		end
		local outcomes = {}
		for _, record in records do
			table.insert(outcomes, record.outcome)
		end
		outcomes = sorted_unique(outcomes)
		if #outcomes ~= 1 or outcomes[1] == "FAILED" or outcomes[1] == "XPASS" then
			error(`Invalid or inconsistent outcomes for {nodeid}: {list_repr(outcomes)}`, 0)
		end
		local median_call = pylib.null
		if outcomes[1] == "PASSED" then
			local values = {}
			for _, record in records do
				table.insert(values, record.call_ns)
			end
			median_call = pylib.median(values)
		end
		tests[nodeid] = pylib.ordered(
			{ criteria = first.criteria, outcome = outcomes[1], median_call_ns = median_call },
			{ "criteria", "outcome", "median_call_ns" }
		)
		table.insert(test_order, nodeid)
	end
	pylib.ordered(tests, test_order)
	local any_passed = false
	for _, nodeid in test_order do
		local record = tests[nodeid]
		if outcomes_count[record.outcome] == nil then
			outcomes_count[record.outcome] = 0
			table.insert(outcomes_order, record.outcome)
		end
		outcomes_count[record.outcome] += 1
		any_passed = any_passed or record.outcome == "PASSED"
	end
	if not any_passed then
		error("No passing feature tests to time", 0)
	end
	local criteria, criteria_outcomes = {}, {}
	for _, nodeid in test_order do
		local record = tests[nodeid]
		for _, ref in record.criteria do
			local id = criterion_id(ref)
			criteria[id] = criteria[id] or {}
			if not criteria[id][record.outcome] then
				criteria[id][record.outcome] = true
			end
		end
	end
	local ids = pylib.sortedKeys(criteria)
	for _, id in ids do
		criteria_outcomes[id] = pylib.array(pylib.sortedKeys(criteria[id]))
	end
	return pylib.ordered({
		schema = SCHEMA,
		configuration = configuration,
		rounds = #runs,
		outcomes = pylib.ordered(outcomes_count, outcomes_order),
		tests = tests,
		criteria = pylib.ordered(criteria_outcomes, ids),
	}, { "schema", "configuration", "rounds", "outcomes", "tests", "criteria" })
end

local function comparable_configuration(report)
	local config = pylib.deepcopy(report.configuration)
	-- the Python interpreter's version is not part of a spec-runner round (the references of a pytest round hold it)
	config.python = nil
	-- New optional fixtures are inactive on older lanes unless explicitly enabled.
	local settings = config.dependency_settings or {}
	config.dependency_settings = nil
	local enabled = {}
	for name, on in settings do
		if on then
			table.insert(enabled, name)
		end
	end
	table.sort(enabled)
	return config, pylib.array(enabled)
end

--- Whether a spec lane's reference predates the Luau spec port: its tests carry pytest node ids, or its receipt records the
--- id migration. Luau receipts time a test's whole run (fixture setup and cleanup included) where the accepted pytest values
--- are the call phase alone, so the two are not graded against each other.
function bench.predates_spec_port(lane: string, baseline_path: string, control): boolean
	if SUITE_PATHS[lane] == nil or SUITE_PATHS[lane].suite == nil then
		return false
	end
	for id in control.tests or {} do
		if string.find(id, ".py::", 1, true) then
			return true
		end
	end
	local receipt = string.gsub(baseline_path, "%.json$", ".source.json")
	if receipt ~= baseline_path and pylib.isFile(receipt) then
		return pylib.get(read(receipt), "id_migration") ~= nil
	end
	return false
end

function bench.grade(control, candidate, tolerance, floor_ns)
	local control_config, control_enabled = comparable_configuration(control)
	local candidate_config, candidate_enabled = comparable_configuration(candidate)
	if
		control.schema ~= candidate.schema
		or not pylib.equal(control_config, candidate_config)
		or not pylib.equal(control_enabled, candidate_enabled)
	then
		error("The baseline needs the same runner, suite, target, Python and dependency settings", 0)
	end
	if math.min(control.rounds, candidate.rounds) < 3 or control.rounds ~= candidate.rounds then
		error("Use the same number of rounds for both runs, with at least three", 0)
	end
	-- Performance gates are report-only for now: compare the workloads both runs have, and name the rest
	-- (see workload_changes) instead of rejecting the lane when tests are added, removed or renamed.
	local shared = {}
	for _, nodeid in pylib.keys(control.tests) do
		if candidate.tests[nodeid] ~= nil then
			table.insert(shared, nodeid)
		end
	end
	if #shared == 0 then
		-- nothing was compared: that is not a pass (workload_changes names what differs)
		return pylib.array({ "not comparable: the baseline and this run have no workload in common" })
	end
	local failures = pylib.array({})
	for _, nodeid in shared do
		local before = control.tests[nodeid]
		local after = candidate.tests[nodeid]
		if not pylib.equal(before.criteria, after.criteria) then
			table.insert(failures, `{nodeid}: requirement mapping changed`)
		end
		if before.outcome ~= after.outcome then
			table.insert(failures, `{nodeid}: {before.outcome} became {after.outcome}`)
		end
		if before.outcome ~= "PASSED" or after.outcome ~= "PASSED" then
			continue
		end
		local previous_ms = before.median_call_ns / 1000000
		local current_ms = after.median_call_ns / 1000000
		if after.median_call_ns > before.median_call_ns * (1 + tolerance) + floor_ns then
			table.insert(
				failures,
				`{nodeid}: median call time increased from {pylib.fixed(previous_ms, 3)} ms to {pylib.fixed(current_ms, 3)} ms`
			)
		end
	end
	return failures
end

--- Workloads only the candidate has ("new, untimed": no reference yet) and only the reference has ("retired").
function bench.workload_changes(control, candidate)
	local added, removed = pylib.array({}), pylib.array({})
	for nodeid in candidate.tests do
		if control.tests[nodeid] == nil then
			table.insert(added, nodeid)
		end
	end
	for nodeid in control.tests do
		if candidate.tests[nodeid] == nil then
			table.insert(removed, nodeid)
		end
	end
	table.sort(added)
	table.sort(removed)
	return added, removed
end

function bench.provenance(lane)
	local revision = pylib.output({ "git", "rev-parse", "HEAD" }, { cwd = REPO })
	local status = pylib.run({ "git", "status", "--porcelain" }, { cwd = REPO }).stdout
	local worktree = pylib.array(pylib.splitlines(status))
	local record = {
		revision = revision,
		worktree = worktree,
		system = pylib.strip(pylib.run({ "uname", "-sr" }).stdout),
		machine = uname("-m"),
	}
	local order = { "revision", "worktree", "system", "machine" }
	-- the Python interpreter matters only to the lane that still runs under pytest
	if lane == "neocloud-ui" then
		local version, platform_name = python_facts()
		record.python = version
		record.system = platform_name
		table.insert(order, 3, "python")
	end
	return pylib.ordered(record, order)
end

local function truthy_env(key: string): boolean
	local value = pylib.env(key)
	return value ~= nil and value ~= ""
end

function bench.run(args, manifest)
	local out = pylib.resolve(args.out)
	pylib.mkdirs(out)
	if #pylib.listdir(out) > 0 then
		error(`Use an empty results directory: {out}`, 0)
	end
	local inventory = bench.validate(out, manifest)
	if args.baseline and not args.runner then
		error("--baseline needs a stable --runner identifier", 0)
	end
	local extra = strip_separator(args.pytest_args)
	if args.suite == "embedding" and not truthy_env("NEOC_EMBEDDING_BIN") then
		error("The embedding lane requires the prebuilt Rust acceptance fixture", 0)
	end
	if args.suite == "neocloud-embedded" then
		if uname("-s") ~= "Linux" or pylib.strip(pylib.run({ "id", "-u" }).stdout) == "0" or not truthy_env("NEOCLOUD_BIN") then
			error("The embedded lane needs NEOCLOUD_BIN and a non-root Linux user", 0)
		end
		for _, option in extra do
			if option == "docker" or option == "--target=docker" then
				error("The embedded lane uses --target local", 0)
			end
		end
		local has_target = false
		for _, option in extra do
			if option == "--target" or pylib.startsWith(option, "--target=") then
				has_target = true
			end
		end
		if not has_target then
			extra = table.clone(extra)
			table.insert(extra, "--target")
			table.insert(extra, "local")
		end
	end
	local host = bench.provenance(args.suite)
	local input_keys = {
		"NEOC_BIN",
		"NEOCLOUD_BIN",
		"NEOC_IMAGE",
		"NEOCLOUD_IMAGE",
		"NEOC_NATIVE_BUILDER_IMAGE",
		"SPEC_IMAGE_TAG",
		"NEOCLOUD_EMBEDDED_IMAGE_ID",
		"NEOCLOUD_EMBEDDED_BINARY_SHA256",
		"NEOC_EMBEDDING_BIN",
	}
	local inputs = {}
	for _, key in input_keys do
		inputs[key] = pylib.env(key) or pylib.null
	end
	local provenance = {}
	local provenance_order = {}
	for _, key in pylib.keys(host) do
		provenance[key] = host[key]
		table.insert(provenance_order, key)
	end
	provenance.suite = args.suite
	provenance.pytest_args = pylib.array(extra)
	provenance.runner = args.runner or pylib.null
	provenance.inputs = pylib.ordered(inputs, input_keys)
	for _, key in { "suite", "pytest_args", "runner", "inputs" } do
		table.insert(provenance_order, key)
	end
	write(out .. "/provenance.json", pylib.ordered(provenance, provenance_order))
	local runs = {}
	local expected_selection = nil
	local failures = pylib.array({})
	local changes = pylib.ordered({ new_untimed = pylib.array({}), retired = pylib.array({}) }, { "new_untimed", "retired" })
	local criteria = {}
	for _, story in inventory.stories do
		for _, ac in story.criteria do
			criteria[ac.id] = true
		end
	end
	for number = 1, args.rounds do
		local directory = out .. "/" .. string.format("round-%02d", number)
		local code, selection
		local spec_lane = SUITE_PATHS[args.suite].suite ~= nil
		if spec_lane then
			code, selection = bench.spec_run(directory, args.suite, extra)
		else
			code, selection = bench.pytest_run(directory, args.suite, extra)
		end
		if code ~= 0 then
			table.insert(failures, `Round {number}: {if spec_lane then "the spec run" else "pytest"} exited {code}, see {directory}/{if spec_lane then "spec" else "pytest"}.log`)
		end
		if not selection then
			table.insert(failures, `Round {number}: no selection receipt`)
			continue
		end
		if expected_selection == nil then
			expected_selection = selection
		end
		if not pylib.equal(selection, expected_selection) then
			table.insert(failures, `Round {number}: selected tests, order, criteria or target changed`)
		end
		local ok, record = pcall(function()
			local rec = if spec_lane then bench.summarize_spec(selection, directory) else bench.summarize(selection, directory)
			for _, test in rec do
				for _, ref in test.criteria do
					if not criteria[criterion_id(ref)] then
						error("Selected a test outside the validated requirement inventory", 0)
					end
				end
			end
			return rec
		end)
		if ok then
			table.insert(runs, record)
		else
			table.insert(failures, `Round {number}: {record}`)
		end
	end
	if #failures == 0 then
		local settings_keys = {
			"NEOCLOUD_SPEC_VALKEY_URL",
			"NEOCLOUD_SPEC_KAFKA_BROKERS",
			"NEOCLOUD_SPEC_KAFKA_IMAGE",
			"NEOCLOUD_SPEC_COLD_EMBEDDED",
			"NEOC_EMBEDDING_BIN",
			"SPEC_SKIP_CARGO",
		}
		local settings = {}
		for _, key in settings_keys do
			settings[key] = truthy_env(key)
		end
		local platform_name = string.lower(uname("-s"))
		local configuration = pylib.ordered({
			suite = args.suite,
			target = expected_selection.target,
			runner = args.runner or pylib.null,
			machine = host.machine,
			platform = platform_name,
			dependency_settings = pylib.ordered(settings, settings_keys),
		}, { "suite", "target", "runner", "machine", "platform", "dependency_settings" })
		local ok, failure = pcall(function()
			local report = bench.aggregate(runs, configuration)
			write(out .. "/baseline.json", report)
			if args.baseline then
				local control = read(args.baseline)
				if bench.predates_spec_port(args.suite, args.baseline, control) then
					table.insert(failures, "reference predates the Luau spec port: recalibrate (its timings are pytest call phases, these are whole test runs)")
				else
					for _, problem in bench.grade(control, report, args.tolerance, args.noise_floor_ms * 1000000) do
						table.insert(failures, problem)
					end
				end
				local added, removed = bench.workload_changes(control, report)
				changes = pylib.ordered({ new_untimed = added, retired = removed }, { "new_untimed", "retired" })
				for _, nodeid in added do
					print(`new, untimed: {nodeid}`)
				end
				for _, nodeid in removed do
					print(`retired: {nodeid}`)
				end
			end
			local round_label = if args.rounds == 1 then "round" else "rounds"
			local parts = {}
			for _, state in pylib.sortedKeys(report.outcomes) do
				table.insert(parts, `{report.outcomes[state]} {state}`)
			end
			local count = 0
			for _ in report.criteria do
				count += 1
			end
			print(`Selected {count} criteria over {args.rounds} {round_label} ({table.concat(parts, ", ")})`)
		end)
		if not ok then
			table.insert(failures, tostring(failure))
		end
	end
	local gate = { passed = #failures == 0, problems = failures, new_untimed = changes.new_untimed, retired = changes.retired }
	write(out .. "/gate.json", pylib.ordered(gate, { "passed", "problems", "new_untimed", "retired" }))
	print(`Feature benchmark records: {out}`)
	for _, failure in failures do
		pylib.eprint(failure)
	end
	return if #failures > 0 then 1 else 0
end

--- Grade a finished platform run. Its report must exist when a story's criterion names the comparison: a run that
--- exits cleanly without one has not shown the criterion to hold. An ungated comparison (cron's only metric has no
--- reference) is reported and never fails for being not comparable.
function bench.graded_platform(out, case, manifest)
	local report = out .. "/samples/baseline.json"
	if not pylib.exists(report) then
		if ratio_lanes.gated_comparisons(manifest)[case] then
			pylib.eprint(`missing report for gated criterion: {case} produced no {report}`)
			return 1
		end
		return 0
	end
	return bench.graded(out, "platform", ratio_lanes.platform_ratios(read(report)), manifest)
end

--- Grade a finished paired run against the criterion (ratio_gate) and keep the verdict beside its results.
function bench.graded(out, lane, ratios, manifest)
	local result = ratio_lanes.grade(lane, ratios, manifest)
	write(out .. "/ratio.json", result)
	local problems = ratio_lanes.ratio_gate.problems(result)
	for _, problem in problems do
		pylib.eprint(problem)
	end
	return if #problems > 0 then 1 else 0
end

function bench.compare(args, manifest)
	local out = pylib.resolve(args.out)
	pylib.mkdirs(out)
	if #pylib.listdir(out) > 0 then
		error(`Use an empty results directory: {out}`, 0)
	end
	local case = manifest.comparisons[args.case]
	local record = { case = args.case }
	local record_order = { "case" }
	for _, key in pylib.keys(case) do
		record[key] = case[key]
		table.insert(record_order, key)
	end
	record.provenance = bench.provenance()
	table.insert(record_order, "provenance")
	write(out .. "/comparison.json", pylib.ordered(record, record_order))
	if case.harness == "cli" then
		args.rounds = args.rounds or 10
		local code = cli_cases.compare_cli(args, out)
		local summary = read(out .. "/summary.json")
		if code ~= 0 then
			return code
		end
		return bench.graded(out, "cli", ratio_lanes.cli_ratios({ cases = { [args.case] = summary } }))
	end
	if case.harness == "platform" then
		if #args.pytest_args > 0 then
			error("Use platform/run.sh for platform baseline grading and suite options", 0)
		end
		local env = environ()
		env.FEATURE_SAMPLES = out .. "/samples"
		local operation = string.gsub(args.case, "^platform%-", "")
		local rounds = args.rounds or (if operation == "cron" then 3 else 10)
		local command = { "bash", HERE .. "/platform/run.sh", "--case", operation, "--rounds", tostring(rounds) }
		local code = process(command, REPO, env, out .. "/benchmark.log")
		if code ~= 0 then
			return code
		end
		return bench.graded_platform(out, args.case)
	end
	local env = environ()
	env.BENCH_RESULTS = out .. "/samples"
	local command
	if case.harness == "neighbors" then
		if #args.pytest_args > 0 then
			error("Configure the neighbours benchmark with its NEIGHBOR_* environment variables", 0)
		end
		command = { "bash", OPENRESTY .. "/neighbors/measure.sh" }
	else
		env.BENCH_WORKLOAD = args.case
		command = { "bash", OPENRESTY .. "/run.sh" }
		for _, option in strip_separator(args.pytest_args) do
			table.insert(command, option)
		end
	end
	return process(command, REPO, env, out .. "/benchmark.log")
end

-- ---------------------------------------------------------------------------------------------------------------
-- Command line (argparse, with the subcommands' `REMAINDER` of pytest arguments)

local function usage(message: string)
	error({ usage = message }, 0)
end

local function positive(value, name)
	local number = tonumber(value)
	if number == nil or number ~= math.floor(number) then
		usage(`argument {name}: invalid positive value: '{value}'`)
	end
	if number < 1 then
		usage(`argument {name}: use a positive integer`)
	end
	return number
end

local function nonnegative(value, name)
	local number = tonumber(value)
	if number == nil then
		usage(`argument {name}: invalid nonnegative value: '{value}'`)
	end
	if not pylib.isFinite(number) or number < 0 then
		usage(`argument {name}: use a finite non-negative number`)
	end
	return number
end

--- Parses `argv` for a subcommand: `options` maps a flag to {key, convert?}; from the first argument that is not a
--- known option (or from `--`) on, everything is `pytest_args` when `remainder` is set.
local function parse_command(argv, options, remainder)
	local values = {}
	local i = 1
	while i <= #argv do
		local arg = argv[i]
		if arg == "--" then
			break
		end
		local name, inline = string.match(arg, "^(%-%-[^=]+)=(.*)$")
		name = name or arg
		local option = options[name]
		if option then
			local text = inline
			if text == nil then
				i += 1
				text = argv[i]
				if text == nil then
					usage(`argument {name}: expected one argument`)
				end
			end
			values[option[1]] = if option[2] then option[2](text, name) else text
			i += 1
		elseif string.sub(arg, 1, 2) == "--" and not remainder then
			usage(`unrecognized arguments: {arg}`)
		elseif remainder then
			break
		else
			usage(`unrecognized arguments: {arg}`)
		end
	end
	values.pytest_args = {}
	if remainder then
		for j = i, #argv do
			table.insert(values.pytest_args, argv[j])
		end
	end
	return values
end

local function main(argv)
	local manifest = read(FEATURES)
	local command = argv[1]
	if command == nil then
		usage("the following arguments are required: command")
	end
	local rest = {}
	for i = 2, #argv do
		table.insert(rest, argv[i])
	end
	local args
	if command == "validate" then
		args = parse_command(rest, { ["--out"] = { "out" } }, false)
	elseif command == "run" then
		args = parse_command(rest, {
			["--suite"] = { "suite", function(text)
				if not SUITE_PATHS[text] then
					usage(`argument --suite: invalid choice: '{text}'`)
				end
				return text
			end },
			["--out"] = { "out" },
			["--rounds"] = { "rounds", positive },
			["--runner"] = { "runner" },
			["--baseline"] = { "baseline" },
			["--tolerance"] = { "tolerance", nonnegative },
			["--noise-floor-ms"] = { "noise_floor_ms", nonnegative },
		}, true)
		for _, required in { "suite", "out" } do
			if args[required] == nil then
				usage(`the following arguments are required: --{required}`)
			end
		end
		args.rounds = args.rounds or 3
		args.tolerance = args.tolerance or 0.15
		args.noise_floor_ms = args.noise_floor_ms or 5
	elseif command == "compare" then
		args = parse_command(rest, {
			["--case"] = { "case", function(text)
				if manifest.comparisons[text] == nil then
					usage(`argument --case: invalid choice: '{text}'`)
				end
				return text
			end },
			["--out"] = { "out" },
			["--rounds"] = { "rounds", positive },
			["--neoc-bin"] = { "neoc_bin" },
			["--resty-bin"] = { "resty_bin" },
		}, true)
		for _, required in { "case", "out" } do
			if args[required] == nil then
				usage(`the following arguments are required: --{required}`)
			end
		end
		args.neoc_bin = args.neoc_bin or pylib.env("NEOC_BIN") or "neoc"
		args.resty_bin = args.resty_bin or pylib.env("RESTY_BIN") or "resty"
	else
		usage(`argument command: invalid choice: '{command}'`)
	end
	local ok, result = pcall(function()
		if command == "run" then
			return bench.run(args, manifest)
		elseif command == "compare" then
			return bench.compare(args, manifest)
		end
		if args.out then
			bench.validate(pylib.resolve(args.out), manifest)
		else
			local directory = pylib.mkdtemp("neoc-feature-collection-")
			local done, failure = pcall(bench.validate, directory, manifest)
			pylib.rmtree(directory)
			if not done then
				error(failure, 0)
			end
		end
		return 0
	end)
	if not ok then
		pylib.eprint(`Feature benchmark: {tostring(result)}`)
		return 1
	end
	return result
end

if pylib.isMain("bench.luau") then
	pylib.exit(main)
end

return bench

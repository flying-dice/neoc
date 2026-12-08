-- Steps for scripts/features/affected.feature. The selector is a black box: it is run as CI runs it, in a Git
-- repository, and only its JSON output is read.

local json = require("@std/json")
local process = require("@lute/process")
local tooling = require("../../tooling")

local function selector(): string
	return tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/affected.luau`)
end
local GIT = { "git", "-c", "user.name=spec", "-c", "user.email=spec@example.invalid", "-c", "commit.gpgsign=false" }

local counter = 0

local function git(context, ...: string): string
	local argv = table.clone(GIT)
	for _, a in { ... } do
		table.insert(argv, a)
	end
	local run = tooling.run(argv, { cwd = context.repo })
	assert(run.ok, `git {table.concat({ ... }, " ")} failed: {run.stderr}`)
	return tooling.trim(run.stdout)
end

local function write(context, path: string, text: string)
	tooling.writeFile(`{context.repo}/{path}`, text)
end

local function commit(context, message: string): string
	git(context, "add", "-A")
	git(context, "commit", "-q", "--allow-empty", "-m", message)
	return git(context, "rev-parse", "HEAD")
end

local function writeWorkspace(context)
	local members = table.clone(context.crates)
	table.sort(members)
	local quoted = {}
	for _, m in members do
		table.insert(quoted, `"crates/{m}"`)
	end
	write(context, "Cargo.toml", `[workspace]\nresolver = "2"\nmembers = [{table.concat(quoted, ", ")}]\n`)
	for _, name in members do
		local deps = ""
		for _, d in context.deps[name] or {} do
			deps ..= `{d} = \{ path = "../{d}" }\n`
		end
		write(
			context,
			`crates/{name}/Cargo.toml`,
			`[package]\nname = "{name}"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\n{deps}`
		)
		if not tooling.exists(`{context.repo}/crates/{name}/src/lib.rs`) then
			write(context, `crates/{name}/src/lib.rs`, "")
		end
	end
end

local function select(context, base: string)
	local out = tooling.run(
		{ process.execPath(), "run", selector(), "--base", base, "--head", "HEAD" },
		{ cwd = context.repo }
	)
	assert(out.exitcode == 0, out.stderr)
	context.result = json.deserialize(out.stdout)
end

local function ensureSelected(context)
	if context.result == nil then
		select(context, context.base)
	end
end

local function register(step: (string, (any, ...string) -> ()) -> ())
	step("a workspace with the crates {names}", function(context, names)
		context.crates = {}
		for _, n in tooling.split((string.gsub(names, " and ", ",")), ",") do
			if tooling.trim(n) ~= "" then
				table.insert(context.crates, tooling.trim(n))
			end
		end
		git(context, "init", "-q")
		writeWorkspace(context)
	end)

	step("{crate} depends on {dep}", function(context, crate, dep)
		context.deps[crate] = context.deps[crate] or {}
		table.insert(context.deps[crate], dep)
		writeWorkspace(context)
	end)

	local function base(context)
		for _, path in {
			"examples/text_utils/main.luau",
			"examples/hash-tool/rust/src/lib.rs",
			"crates/neoc-module/tests/fixture/src/lib.rs",
			"README.md",
			"crates/neoc/README.md",
			"crates/neoc/docs/guide.md",
			"crates/neoc/templates/app/README.md",
			"crates/neoc/src/extra.rs",
			"crates/neoc-vm-core/src/extra.rs",
			"crates/neocloud/requirements/stories/001-serve.md",
			"crates/neoc/requirements/stories/001-run.md",
			"Cargo.lock",
		} do
			if not tooling.exists(`{context.repo}/{path}`) then
				write(context, path, "base\n")
			end
		end
		context.base = commit(context, "base")
	end
	step("the base commit is made", base)
	step("the base commit is made again", base)

	step('"{path}" embeds "{target}" with include_str!', function(context, path, target)
		write(context, path, `pub const TEXT: &str = include_str!("{target}");\n`)
	end)

	step('I change "{path}"', function(context, path)
		counter += 1
		write(context, path, `changed {counter}\n`)
		commit(context, `change {path}`)
	end)

	step('I delete "{path}"', function(context, path)
		assert(tooling.run({ "rm", `{context.repo}/{path}` }).ok)
		commit(context, `delete {path}`)
	end)

	step('I rename "{old}" to "{new}"', function(context, old, new)
		local folder = string.match(`{context.repo}/{new}`, "^(.*)/[^/]*$")
		tooling.run({ "mkdir", "-p", folder })
		git(context, "mv", old, new)
		commit(context, `rename {old}`)
	end)

	step('I run the selector with the base "{base}"', function(context, base)
		select(context, base)
	end)

	step('the packages are "{names}"', function(context, names)
		ensureSelected(context)
		local expected = {}
		for _, n in tooling.split(names, ",") do
			table.insert(expected, tooling.trim(n))
		end
		local actual = table.concat(context.result.packages, ",")
		assert(actual == table.concat(expected, ","), actual)
	end)

	step("no package is selected", function(context)
		ensureSelected(context)
		assert(#context.result.packages == 0, table.concat(context.result.packages, ","))
	end)

	step("the change is documentation only", function(context)
		ensureSelected(context)
		assert(context.result.docs_only == true, json.serialize(context.result))
	end)

	step("the change is not documentation only", function(context)
		ensureSelected(context)
		assert(context.result.docs_only == false, json.serialize(context.result))
	end)

	step("the {suite} spec runs", function(context, suite)
		ensureSelected(context)
		assert(context.result[`spec_{suite}`] == true, json.serialize(context.result))
	end)

	step("the {suite} spec does not run", function(context, suite)
		ensureSelected(context)
		assert(context.result[`spec_{suite}`] == false, json.serialize(context.result))
	end)

	step("the bench is selected", function(context)
		ensureSelected(context)
		assert(context.result.bench == true, json.serialize(context.result))
	end)

	step('everything runs because "{reason}"', function(context, reason)
		ensureSelected(context)
		assert(
			context.result.full == true and tooling.contains(context.result.reason, reason),
			json.serialize(context.result)
		)
		assert(context.result.cargo_args == "--workspace", json.serialize(context.result))
	end)
end

return register

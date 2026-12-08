-- Steps for scripts/features/lockfiles.feature. The script is a black box: it is run as CI runs it, against a Git
-- repository it is pointed at with --root, and only its exit status and what it printed are read. The projects depend on
-- workspace crates by path alone, so cargo resolves them without the network.

local process = require("@lute/process")
local tooling = require("../../tooling")

local function script(): string
	return tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/lockfiles.luau`)
end

local function write(context, path: string, text: string)
	tooling.writeFile(`{context.repo}/{path}`, text)
end

local function track(context)
	assert(tooling.run({ "git", "add", "-A" }, { cwd = context.repo }).ok)
end

local function writeWorkspace(context)
	local names = tooling.keys(context.workspace)
	local quoted = {}
	for _, name in names do
		table.insert(quoted, `"crates/{name}"`)
	end
	write(context, "Cargo.toml", `[workspace]\nresolver = "2"\nmembers = [{table.concat(quoted, ", ")}]\n`)
	for _, name in names do
		write(
			context,
			`crates/{name}/Cargo.toml`,
			`[package]\nname = "{name}"\nversion = "{context.workspace[name]}"\nedition = "2021"\n`
		)
		write(context, `crates/{name}/src/lib.rs`, "")
	end
	track(context)
end

local function writeProject(context, project: string)
	local depth = string.rep("../", #tooling.split(project, "/"))
	local deps = ""
	for _, d in context.projects[project] do
		deps ..= `{d} = \{ path = "{depth}crates/{d}" }\n`
	end
	local name = string.gsub(project, "/", "-")
	-- a [workspace] of its own: the project is outside the repository's workspace, as the real ones are
	write(
		context,
		`{project}/Cargo.toml`,
		`[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n{deps}\n[workspace]\n`
	)
	write(context, `{project}/src/lib.rs`, "")
	track(context)
end

local function run(context, command: string)
	context.run = tooling.run({ process.execPath(), "run", script(), command, "--root", context.repo })
end

local function register(step: (string, (any, ...string) -> ()) -> ())
	local function workspaceCrate(context, name: string, version: string)
		if not tooling.isDir(`{context.repo}/.git`) then
			assert(tooling.run({ "git", "init", "-q", context.repo }).ok)
		end
		context.workspace[name] = version
		writeWorkspace(context)
	end
	step("a workspace whose crate {name} is at version {version}", workspaceCrate)
	step("a workspace crate {name} at version {version}", workspaceCrate)

	step('a project "{project}" outside the workspace with a path dependency on {dep}', function(context, project, dep)
		context.projects[project] = { dep }
		writeProject(context, project)
	end)

	step('a project "{project}" outside the workspace with no path dependency', function(context, project)
		context.projects[project] = {}
		writeProject(context, project)
	end)

	step('the project "{project}" has a current lockfile', function(context, project)
		local made = tooling.run({
			"cargo",
			"generate-lockfile",
			"--offline",
			"--manifest-path",
			`{context.repo}/{project}/Cargo.toml`,
		})
		assert(made.ok, made.stderr)
		track(context)
	end)

	step('the lockfile of "{project}" records {name} at version {version}', function(context, project, name, version)
		local path = `{context.repo}/{project}/Cargo.lock`
		local text = tooling.read(path) :: string
		local escaped = string.gsub(name, "[%^%$%(%)%%%.%[%]%*%+%-%?]", "%%%0")
		local replaced, count = string.gsub(text, `(name = "{escaped}"\nversion = )"[^"]*"`, `%1"{version}"`)
		assert(count == 1, `{name} is not in {path}`)
		tooling.writeFile(path, replaced)
	end)

	step(
		'the project "{project}" also takes a path dependency on {dep}, without updating its lockfile',
		function(context, project, dep)
			table.insert(context.projects[project], dep)
			writeProject(context, project)
		end
	)

	step("I run the lockfile check", function(context)
		run(context, "check")
	end)

	step("I list the lockfile projects", function(context)
		run(context, "list")
	end)

	step("it passes", function(context)
		assert(context.run.exitcode == 0, context.run.stdout .. context.run.stderr)
	end)

	step("it fails", function(context)
		assert(context.run.exitcode ~= 0, context.run.stdout .. context.run.stderr)
	end)

	step('it reports "{text}"', function(context, text)
		local output = context.run.stdout .. context.run.stderr
		assert(tooling.contains(output, text), output)
	end)

	step('the projects are "{projects}"', function(context, projects)
		assert(context.run.exitcode == 0, context.run.stderr)
		local expected = {}
		for _, p in tooling.split(projects, ",") do
			table.insert(expected, tooling.trim(p))
		end
		local actual = {}
		for word in string.gmatch(context.run.stdout, "%S+") do
			table.insert(actual, word)
		end
		assert(table.concat(actual, ",") == table.concat(expected, ","), context.run.stdout)
	end)
end

return register

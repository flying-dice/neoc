-- Unit tests for scripts/lockfiles.luau:
--   scripts/lute.sh run scripts/lockfiles.test.luau
-- (the port of scripts/test_lockfiles.py: every case kept)

local process = require("@lute/process")
local test = require("@std/test")
local runner = require("@std/test/runner")
local lockfiles = require("./lockfiles")
local tooling = require("./tooling")

local SCRIPT = tooling.realpath("scripts/lockfiles.luau")
if not tooling.isFile(SCRIPT) then
	SCRIPT = tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/lockfiles.luau`)
end

local DEPENDENCIES = { ["neoc-module"] = "0.3.0", ["neoc-abi"] = "0.3.0" }

--- A Cargo.lock: { name, version } for a path package, { name, version, source } for any other.
local function lock(...: { string }): string
	local text = "version = 4\n"
	for _, package in { ... } do
		text ..= `\n[[package]]\nname = "{package[1]}"\nversion = "{package[2]}"\n`
		if package[3] then
			text ..= `source = "{package[3]}"\n`
		end
	end
	return text
end

local REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
local CURRENT =
	lock({ "fast_hash", "0.1.0" }, { "neoc-abi", "0.3.0" }, { "neoc-module", "0.3.0" }, { "mlua", "0.11.4", REGISTRY })
local STALE = lock({ "fast_hash", "0.1.0" }, { "neoc-abi", "0.3.0" }, { "neoc-module", "0.2.0" })

local function git(root: string, ...: string)
	local argv = { "git", "-C", root, ... }
	local run = tooling.run(argv)
	assert(run.ok, run.stderr)
end

local function joined(map: { [string]: { string } }): string
	local parts = {}
	for _, name in tooling.keys(map) do
		table.insert(parts, `{name}={table.concat(map[name], ",")}`)
	end
	return table.concat(parts, ";")
end

local function projectsText(found: { lockfiles.Project }): string
	local parts = {}
	for _, project in found do
		local deps = {}
		for _, name in tooling.keys(project.dependencies) do
			table.insert(deps, `{name}={project.dependencies[name]}`)
		end
		table.insert(parts, `{project.lockfile}[{table.concat(deps, ",")}]`)
	end
	return table.concat(parts, ";")
end

test.suite("Rules", function(suite)
	suite:case("a path package is one without a source", function(assert)
		assert.eq(
			joined(lockfiles.pathPackages(CURRENT)),
			joined({ fast_hash = { "0.1.0" }, ["neoc-abi"] = { "0.3.0" }, ["neoc-module"] = { "0.3.0" } })
		)
	end)

	suite:case("a current lockfile is not stale", function(assert)
		assert.eq(#lockfiles.stale("examples/fast_hash/Cargo.lock", CURRENT, DEPENDENCIES), 0)
	end)

	suite:case("a stale lockfile is named with the versions and the fix", function(assert)
		local messages = lockfiles.stale("examples/fast_hash/Cargo.lock", STALE, DEPENDENCIES)
		assert.eq(#messages, 1)
		local message = messages[1]
		assert.that(
			tooling.startsWith(message, "examples/fast_hash/Cargo.lock: records neoc-module 0.2.0"),
			message
		)
		assert.strContains(message, "the workspace is at 0.3.0")
		assert.strContains(message, "cargo update --workspace --manifest-path examples/fast_hash/Cargo.toml")
	end)

	suite:case("a dependency the lockfile lacks is left to cargo", function(assert)
		assert.eq(#lockfiles.stale("p/Cargo.lock", lock({ "p", "0.1.0" }), DEPENDENCIES), 0)
	end)
end)

-- The projects are found from the path-dependency graph of the tracked projects, not from a list or a name.
test.suite("Search", function(suite)
	local root = ""
	local members: { [string]: lockfiles.Member } = {}

	local function write(path: string, text: string, track: boolean?)
		tooling.writeFile(`{root}/{path}`, text)
		if track ~= false then
			git(root, "add", path)
		end
	end

	local function package(folder: string, name: string, version: string, section: string?, standalone: boolean?)
		write(
			`{folder}/Cargo.toml`,
			`[package]\nname = "{name}"\nversion = "{version}"\nedition = "2021"\n{section or ""}`
				.. (if standalone then "\n[workspace]\n" else "")
		)
		write(`{folder}/src/lib.rs`, "")
	end

	local function dependency(tbl: string, name: string): string
		return `\n[{tbl}]\n{name} = \{ path = "../../crates/{name}" }\n`
	end

	suite:beforeEach(function()
		root = tooling.mktemp("lockfiles-search")
		assert(tooling.run({ "git", "init", "-q", root }).ok)
		write("Cargo.toml", '[workspace]\nresolver = "2"\nmembers = ["crates/neoc", "crates/neoc-module"]\n')
		for _, name in { "neoc", "neoc-module" } do
			package(`crates/{name}`, name, "0.3.0")
		end
		members = lockfiles.workspaceMembers(root)
	end)

	suite:afterEach(function()
		tooling.rmrf(root)
	end)

	suite:case("a project is found by its path dependency of any kind", function(assert)
		for _, tbl in { "dependencies", "dev-dependencies", "build-dependencies" } do
			package("examples/a", "a", "0.1.0", dependency(tbl, "neoc-module"), true)
			write("examples/a/Cargo.lock", STALE)
			assert.eq(
				projectsText(lockfiles.projects(root, members)),
				"examples/a/Cargo.lock[neoc-module=0.3.0]",
				tbl
			)
		end
	end)

	suite:case("a standalone crate that shares a workspace crate's name is not a workspace dependency", function(assert)
		package("examples/neoc", "neoc", "0.1.0", nil, true)
		write("examples/neoc/Cargo.lock", lock({ "neoc", "0.1.0" }))
		assert.eq(projectsText(lockfiles.projects(root, members)), "")
	end)

	suite:case("a project whose lockfile does not record its new path dependency is still found", function(assert)
		package("examples/a", "a", "0.1.0", dependency("dependencies", "neoc-module"), true)
		write("examples/a/Cargo.lock", lock({ "a", "0.1.0" }))
		assert.eq(projectsText(lockfiles.projects(root, members)), "examples/a/Cargo.lock[neoc-module=0.3.0]")
	end)

	suite:case("a path dependency on a crate outside the workspace is not one", function(assert)
		package("examples/lib", "neoc-module", "0.1.0", nil, true) -- same name, another manifest path
		package("examples/b", "b", "0.1.0", '\n[dependencies]\nneoc-module = { path = "../lib" }\n', true)
		write("examples/b/Cargo.lock", lock({ "b", "0.1.0" }, { "neoc-module", "0.1.0" }))
		assert.eq(projectsText(lockfiles.projects(root, members)), "")
	end)

	suite:case("untracked and the workspace's own lockfiles are left out", function(assert)
		write("Cargo.lock", CURRENT)
		package("examples/a", "a", "0.1.0", dependency("dependencies", "neoc-module"), true)
		write("examples/a/Cargo.lock", STALE, false)
		assert.eq(projectsText(lockfiles.projects(root, members)), "")
	end)
end)

-- The script run as CI runs it, on a repository of real projects with real lockfiles (offline: path dependencies only).
test.suite("Cli", function(suite)
	local root = ""

	local function write(path: string, text: string)
		tooling.writeFile(`{root}/{path}`, text)
	end

	--- A crate of its own (a `[workspace]` of its own too, unless it is the workspace's member).
	local function crate(folder: string, name: string, version: string, dependencies: string?)
		local own = if tooling.startsWith(folder, "crates/") then "" else "\n[workspace]\n"
		write(
			`{folder}/Cargo.toml`,
			`[package]\nname = "{name}"\nversion = "{version}"\nedition = "2021"\n`
				.. `\n[dependencies]\n{dependencies or ""}{own}`
		)
		write(`{folder}/src/lib.rs`, "")
	end

	local function lockfile(folder: string)
		local run = tooling.run({ "cargo", "generate-lockfile", "--offline", "--manifest-path", `{root}/{folder}/Cargo.toml` })
		assert(run.ok, run.stderr)
	end

	local function check()
		git(root, "add", "-A")
		return tooling.run({ process.execPath(), "run", SCRIPT, "check", "--root", root })
	end

	suite:beforeEach(function()
		root = tooling.mktemp("lockfiles-cli")
		assert(tooling.run({ "git", "init", "-q", root }).ok)
		crate("crates/neoc-module", "neoc-module", "0.3.0")
		write("Cargo.toml", '[workspace]\nresolver = "2"\nmembers = ["crates/neoc-module"]\n')
	end)

	suite:afterEach(function()
		tooling.rmrf(root)
	end)

	suite:case("a stale lockfile reached only through a local crate fails", function(assert)
		crate("examples/helper", "helper", "0.1.0", 'neoc-module = { path = "../../crates/neoc-module" }\n')
		crate("examples/app", "app", "0.1.0", 'helper = { path = "../helper" }\n')
		lockfile("examples/app")
		assert.eq(check().exitcode, 0)
		local path = `{root}/examples/app/Cargo.lock`
		local text = tooling.read(path) :: string
		tooling.writeFile(path, (string.gsub(text, 'version = "0.3.0"', 'version = "0.2.0"')))
		local run = check()
		assert.eq(run.exitcode, 1, run.stdout .. run.stderr)
		assert.strContains(run.stderr, "records neoc-module 0.2.0, but the workspace is at 0.3.0")
	end)

	suite:case("a dependency's dev dependency on a workspace crate is not locked and not followed", function(assert)
		-- a standalone `neoc-module` 0.1.0 must not be judged against the workspace's 0.3.0 through a helper's tests
		write(
			"examples/helper/Cargo.toml",
			'[package]\nname = "helper"\nversion = "0.1.0"\nedition = "2021"\n\n[dev-dependencies]\n'
				.. 'neoc-module = { path = "../../crates/neoc-module" }\n\n[workspace]\n'
		)
		write("examples/helper/src/lib.rs", "")
		crate("examples/app", "neoc-module", "0.1.0", 'helper = { path = "../helper" }\n')
		lockfile("examples/app")
		-- a project that does lock the workspace crate, so the check has one to pass
		crate("examples/ok", "ok", "0.1.0", 'neoc-module = { path = "../../crates/neoc-module" }\n')
		lockfile("examples/ok")
		local run = check()
		assert.eq(run.exitcode, 0, run.stdout .. run.stderr)
		assert.strContains(run.stdout, "examples/ok/Cargo.lock: current")
		assert.strNotContains(run.stdout .. run.stderr, "examples/app")
	end)

	suite:case("an unrelated sibling in a dependency's workspace does not fail a healthy lockfile", function(assert)
		write(
			"examples/helper/Cargo.toml",
			'[package]\nname = "helper"\nversion = "0.1.0"\nedition = "2021"\n\n[workspace]\nmembers = ["sibling"]\n'
		)
		write("examples/helper/src/lib.rs", "")
		write(
			"examples/helper/sibling/Cargo.toml",
			'[package]\nname = "sibling"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n'
				.. 'neoc-module = { path = "../../../crates/neoc-module" }\n'
		)
		write("examples/helper/sibling/src/lib.rs", "")
		-- the project itself is a `neoc-module` at 0.1.0, which Cargo locks; the sibling's 0.3.0 is not in its resolution
		crate("examples/app", "neoc-module", "0.1.0", 'helper = { path = "../helper" }\n')
		lockfile("examples/app")
		crate("examples/ok", "ok", "0.1.0", 'neoc-module = { path = "../../crates/neoc-module" }\n')
		lockfile("examples/ok")
		local run = check()
		assert.eq(run.exitcode, 0, run.stdout .. run.stderr)
		assert.strNotContains(run.stdout .. run.stderr, "records neoc-module")
	end)

	suite:case("cargo decides: a lockfile it accepts is current", function(assert)
		crate("examples/ok", "ok", "0.1.0", 'neoc-module = { path = "../../crates/neoc-module" }\n')
		lockfile("examples/ok")
		assert.eq(check().exitcode, 0)
	end)

	suite:case("a cycle of local crates ends", function(assert)
		crate("examples/a", "a", "0.1.0", 'b = { path = "../b" }\n')
		crate("examples/b", "b", "0.1.0", 'a = { path = "../a" }\nneoc-module = { path = "../../crates/neoc-module" }\n')
		local found = lockfiles.workspaceDependencies(root, "examples/a/Cargo.lock", lockfiles.workspaceMembers(root))
		assert.eq(found["neoc-module"], "0.3.0")
		assert.eq(#tooling.keys(found), 1)
	end)

	suite:case("a valid project with a local crate of a workspace crate's name passes", function(assert)
		crate("examples/other", "neoc-module", "0.1.0")
		crate(
			"examples/app",
			"app",
			"0.1.0",
			'ws = { path = "../../crates/neoc-module", package = "neoc-module" }\n'
				.. 'other = { path = "../other", package = "neoc-module" }\n'
		)
		lockfile("examples/app")
		local run = check()
		assert.eq(run.exitcode, 0, run.stdout .. run.stderr)
		assert.strContains(run.stdout, "examples/app/Cargo.lock: current")
	end)
end)

runner.runRegisteredTests()

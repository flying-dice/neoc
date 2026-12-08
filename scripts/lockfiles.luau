-- Find the lockfiles outside the workspace that record a workspace crate, and check they are current.
--
-- The examples, the module kit's example and the native test fixture are Cargo projects of their own, each with a
-- committed Cargo.lock that records the workspace crates it uses by path (`neoc-module`, `neoc-abi`, ...). A version bump
-- moves those crates, and `cargo build --locked` in a project whose lockfile still records the old version fails. Nothing
-- lists these projects by hand: every tracked Cargo.lock other than the workspace's own, beside a Cargo.toml with a path
-- dependency (normal, dev or build) on a workspace member, is one. Members are matched by manifest path, not by name.
--
--   scripts/lute.sh run scripts/lockfiles.luau list      the project folders, one per line, relative to the repository root
--   scripts/lute.sh run scripts/lockfiles.luau check     fail, naming the file, when one records another version than the workspace
--                                                        crate's, or when `cargo metadata --locked --offline` refuses it (fetched first)
--
--   --root <dir>                   the repository to look in (default: the one this script is in)
--
-- The manifests are read through `cargo metadata`, not parsed; `scripts/lockfiles.test.luau` covers the rules and
-- `scripts/features/lockfiles.feature` specifies the script as a black box. CI runs `check` in the lint job; the images
-- workflow refreshes the listed projects after it stamps a tag's version. This file is also a module (the tests require it).

local json = require("@std/json")
local process = require("@lute/process")
local tooling = require("./tooling")

local lockfiles = {}

export type Member = { name: string, version: string }
export type Project = { lockfile: string, dependencies: { [string]: string } }

local function dirname(path: string): string
	return string.match(path, "^(.*)[/\\][^/\\]*$") or ""
end

local function joinPath(...: string): string
	local parts = { ... }
	local out = parts[1]
	for i = 2, #parts do
		if parts[i] ~= "" then
			out = if out == "" then parts[i] else `{out}/{parts[i]}`
		end
	end
	return out
end

--- `cargo metadata --no-deps` of a manifest, parsed (no download, no lockfile needed).
function lockfiles.cargoMetadata(manifest: string): any
	local run = tooling.run({ "cargo", "metadata", "--no-deps", "--offline", "--format-version", "1", "--manifest-path", manifest })
	if not run.ok then
		error(`Command 'cargo metadata' on {manifest} failed:\n{run.stderr}`)
	end
	return json.deserialize(run.stdout)
end

--- Each workspace member's real directory, with its name and version.
function lockfiles.workspaceMembers(root: string): { [string]: Member }
	local members: { [string]: Member } = {}
	for _, p in lockfiles.cargoMetadata(joinPath(root, "Cargo.toml")).packages do
		members[tooling.realpath(dirname(p.manifest_path))] = { name = p.name, version = p.version }
	end
	return members
end

--- Every Cargo.lock that Git tracks, but the workspace's own, relative to the root (submodules are not searched).
function lockfiles.trackedLockfiles(root: string): { string }
	local listed = tooling.run({ "git", "-C", root, "ls-files", "-z", "--", "*Cargo.lock" })
	if not listed.ok then
		error(`Command 'git ls-files' failed:\n{listed.stderr}`)
	end
	local found = {}
	for _, path in tooling.split(listed.stdout, "\0") do
		if path ~= "" and path ~= "Cargo.lock" then
			table.insert(found, path)
		end
	end
	table.sort(found)
	return found
end

--- The packages a lockfile records without a `source` (the project itself and its path dependencies): each name's
--- versions, more than one when a workspace crate and an unrelated local crate share a name.
function lockfiles.pathPackages(lockText: string): { [string]: { string } }
	local found: { [string]: { string } } = {}
	local blocks = tooling.split(lockText, "[[package]]")
	for i = 2, #blocks do
		local fields: { [string]: string } = {}
		for line in string.gmatch(blocks[i], "[^\n]+") do
			local key, value = string.match(line, '^(%a+) = "([^"]*)"$')
			if key == "name" or key == "version" or key == "source" then
				fields[key] = value
			end
		end
		if fields.source == nil and fields.name ~= nil then
			found[fields.name] = found[fields.name] or {}
			table.insert(found[fields.name], fields.version or "")
		end
	end
	return found
end

--- The workspace crates the project of a lockfile reaches by path (normal, dev or build), directly or through local
--- crates outside the workspace, by manifest path and not by name, with each one's version in the workspace. A
--- standalone crate that shares a workspace crate's name is not one, and a dependency added since the lockfile was
--- written is one. Local manifests are followed once each, so a cycle ends.
function lockfiles.workspaceDependencies(root: string, lockfile: string, members: { [string]: Member }): { [string]: string }
	local found: { [string]: string } = {}
	local visited: { [string]: boolean } = {}
	local start = joinPath(root, dirname(lockfile), "Cargo.toml")
	local pending = { start }
	while #pending > 0 do
		local manifest = table.remove(pending) :: string
		local folder = tooling.realpath(dirname(manifest))
		if visited[folder] then
			continue
		end
		visited[folder] = true
		for _, package in lockfiles.cargoMetadata(manifest).packages do
			-- every member belongs to the scan only in the project's own workspace; of a dependency's, the package
			-- followed alone does (its siblings are not in the project's resolution)
			if manifest ~= start and tooling.realpath(package.manifest_path) ~= tooling.realpath(manifest) then
				continue
			end
			for _, dependency in package.dependencies do
				-- Cargo locks dev-dependencies of the project's own members only, never of a dependency's
				if dependency.path == nil or (dependency.kind == "dev" and manifest ~= start) then
					continue
				end
				local target = tooling.realpath(dependency.path)
				if members[target] ~= nil then
					found[members[target].name] = members[target].version
				elseif tooling.isFile(`{target}/Cargo.toml`) then
					table.insert(pending, `{target}/Cargo.toml`)
				end
			end
		end
	end
	return found
end

--- One message per workspace dependency the lockfile records at another version than the workspace's. A name the
--- lockfile records more than once is ambiguous (a local crate of that name too): it is left to cargo, whose
--- `--locked` resolution matches by manifest path.
function lockfiles.stale(lockfile: string, lockText: string, dependencies: { [string]: string }): { string }
	local recorded = lockfiles.pathPackages(lockText)
	local messages = {}
	for _, name in tooling.keys(dependencies) do
		local version = dependencies[name]
		local seen = recorded[name] or {}
		if #seen == 1 and seen[1] ~= version then
			local folder = dirname(lockfile)
			table.insert(
				messages,
				`{lockfile}: records {name} {seen[1]}, but the workspace is at {version}; run `
					.. `\`cargo update --workspace --manifest-path {if folder == "" then "." else folder}/Cargo.toml\` and commit it`
			)
		end
	end
	return messages
end

--- The lockfiles outside the workspace whose project depends on a workspace crate by path, each with those crates.
function lockfiles.projects(root: string, members: { [string]: Member }): { Project }
	local found: { Project } = {}
	for _, lockfile in lockfiles.trackedLockfiles(root) do
		if not tooling.isFile(joinPath(root, dirname(lockfile), "Cargo.toml")) then
			continue
		end
		local dependencies = lockfiles.workspaceDependencies(root, lockfile, members)
		if next(dependencies) ~= nil then
			table.insert(found, { lockfile = lockfile, dependencies = dependencies })
		end
	end
	return found
end

--- Fetch the project's locked dependencies, then resolve it with `cargo metadata --locked --offline`: cargo's
--- complaint when either refuses the lockfile as committed, nil when it resolves unchanged.
function lockfiles.cargoRefuses(root: string, lockfile: string): string?
	local manifest = joinPath(root, dirname(lockfile), "Cargo.toml")
	for _, command in
		{ { "cargo", "fetch", "--locked" }, { "cargo", "metadata", "--locked", "--offline", "--format-version", "1" } }
	do
		local argv = table.clone(command)
		table.insert(argv, "--manifest-path")
		table.insert(argv, manifest)
		local run = tooling.run(argv, { cwd = root })
		if not run.ok then
			return `{lockfile}: \`{table.concat(command, " ")}\` failed:\n{tooling.trim(run.stderr)}`
		end
	end
	return nil
end

function lockfiles.check(root: string): number
	local found = lockfiles.projects(root, lockfiles.workspaceMembers(root))
	if #found == 0 then
		tooling.eprint("no project outside the workspace depends on a workspace crate by path")
		return 1
	end
	local failures = {}
	for _, project in found do
		-- cargo decides: a lockfile its locked resolution accepts is current, whatever the versions suggest; when it
		-- refuses, a stale version says what to do, and cargo's own complaint is given when none can be named
		local failure = lockfiles.cargoRefuses(root, project.lockfile)
		if failure then
			local text = tooling.read(joinPath(root, project.lockfile)) or ""
			local messages = lockfiles.stale(project.lockfile, text, project.dependencies)
			failure = if #messages > 0 then table.concat(messages, "\n") else failure
			table.insert(failures, failure)
		else
			print(`{project.lockfile}: current`)
		end
	end
	for _, failure in failures do
		tooling.eprint(failure)
	end
	return if #failures > 0 then 1 else 0
end

local USAGE = "usage: lockfiles.luau [-h] [--root ROOT] {list,check}"

function lockfiles.main(): number
	local script = process.args[1]
	local root = tooling.realpath(joinPath(dirname(script), ".."))
	if dirname(script) == "" then
		root = tooling.realpath("..")
	end
	local command: string? = nil
	local argv = process.args
	local i = 2
	while argv[i] ~= nil do
		local arg = argv[i]
		if arg == "-h" or arg == "--help" then
			print(USAGE)
			return 0
		elseif arg == "--root" then
			i += 1
			if argv[i] == nil then
				tooling.eprint(`{USAGE}\nlockfiles.luau: error: argument --root: expected one argument`)
				return 2
			end
			root = argv[i]
		elseif string.sub(arg, 1, 7) == "--root=" then
			root = string.sub(arg, 8)
		elseif (arg == "list" or arg == "check") and command == nil then
			command = arg
		else
			tooling.eprint(`{USAGE}\nlockfiles.luau: error: invalid argument: {arg}`)
			return 2
		end
		i += 1
	end
	if command == nil then
		tooling.eprint(`{USAGE}\nlockfiles.luau: error: the following arguments are required: command`)
		return 2
	end
	root = tooling.realpath(root)
	if command == "list" then
		for _, project in lockfiles.projects(root, lockfiles.workspaceMembers(root)) do
			print(dirname(project.lockfile))
		end
		return 0
	end
	return lockfiles.check(root)
end

if tooling.isMain("lockfiles.luau") then
	tooling.guard(lockfiles.main)
end

return lockfiles

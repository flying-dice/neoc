-- Select what a change can affect, so CI tests that and nothing else.
--
-- One selector, one source of truth: every workflow asks this script (through the `affected` composite action) what to
-- run. It lists the files changed between a base and a head, maps each to the workspace package whose directory holds it
-- (`cargo metadata`), expands to everything that depends on a changed package, transitively (normal, dev and build
-- dependencies), and reports which products are affected. See the "CI: only what a change can affect" section of
-- AGENTS.md for the rules and how a new suite plugs in.
--
--   scripts/lute.sh run scripts/affected.luau --base <sha> --head <sha>            changed files from `git diff base head`
--   scripts/lute.sh run scripts/affected.luau --base <sha> --head <sha> --merge-base   ... from the merge base (a pull request)
--   scripts/lute.sh run scripts/affected.luau --full-reason "nightly"              run everything
--   scripts/lute.sh run scripts/affected.luau --files-from list.txt                 take the changed files from a list instead of git
--   scripts/lute.sh run scripts/affected.luau --github-output "$GITHUB_OUTPUT"      also append the outputs for a workflow
--
-- The rules are the tables below; `scripts/affected.test.luau` covers them and `scripts/gherkin.luau` (the Gherkin of scripts/features/affected.feature) specifies the entry point on temporary Git repositories.
-- This file is also a module (the tests require it): it runs only when it is the script Lute was asked to run.

local json = require("@std/json")
local process = require("@lute/process")
local tooling = require("./tooling")

local affected = {}

-- Paths that cannot change what runs: prose and agent configuration. A change made only of these runs the doc checks.
-- Markdown is NOT listed by extension: whether a file is documentation depends on where it is and whether the build
-- reads it (see `isDocs`). The vaults' stories and index are read by the spec and the bench (see STORY_VAULT).
local DOCS = {
	"requirements/*",
	"*/requirements/*",
	"_docs/*",
	".claude/*",
	".agents/*",
	".issues/*",
	".gitmodules",
	".gitignore",
	"CODEOWNERS",
	"LICENSE*",
	".github/pull_request_template.md",
}
-- Documentation that lives inside a package directory is only the prose a reader opens: its docs/ and requirements/
-- folders and the Markdown at its root (README.md, CHANGELOG.md). Everything else under a package directory (templates,
-- console assets, fixtures, any .md among them) is an input of that package, and so is any file its sources embed with
-- include_str!/include_bytes!. This is derived from the layout and the sources, so a new template needs no list entry.
local PACKAGE_PROSE_DIRS = { "docs/", "requirements/" }
-- The story vaults are read by the spec's traceability harness (collection fails when a story or criterion changes
-- under a test) and by `bench.py validate`: crates/<product>/requirements/{index.md,stories/*}.
-- Except where the content is test input: an example project's README is read by the spec (spec/neoc/test_examples.py).
local NOT_DOCS = { "examples/*" }

-- The log of Lute's bugs: feature files cite its files, and the features suite fails a citation of a file that is gone.
local LUTE_ISSUES = ".issues/lute/"

-- A shared root: it changes how every crate builds, is linted or is checked, so everything runs.
local FULL = {
	"Cargo.toml",
	"Cargo.lock",
	"rust-toolchain.toml",
	"clippy.toml",
	"rustfmt.toml",
	"deny.toml",
	".cargo/*",
	".github/workflows/*",
	".github/actions/*",
	"scripts/affected.luau",
	"scripts/affected.test.luau",
	"scripts/gherkin.luau",
	"scripts/tooling.luau",
	"scripts/features/*",
	"scripts/check-toolchain-pin.luau",
	-- every job's steps and the image they run in (decision 042): a change to either changes how everything runs
	"scripts/ci.luau",
	"scripts/ci.test.luau",
	"tooling/ci/*",
	-- the other files the CI image is built from (tooling/ci/Dockerfile.dockerignore): a new image runs every job
	"scripts/lute.sh",
	"spec/requirements.txt",
}

-- Paths that touch an image or a benchmark and no Rust package, even when they sit inside a package's directory.
local IMAGE_FILES = {
	"Dockerfile",
	".dockerignore",
	"crates/neocloud/Dockerfile",
	"crates/neocloud/compose.yaml",
	"crates/neocloud/nginx.conf",
}
local BENCH = { "crates/neocloud/benchmarks/*", "crates/neoc/benchmarks/*" }
-- Installers are shipped, not built or tested here; the coverage tool is run by hand, and its rules are checked by the
-- lint job (scripts/lute-coverage.check.luau, scripts/lute.check.sh), which runs on every change, as does the lockfile check.
local INERT = {
	"scripts/install.sh",
	"scripts/install.check.luau",
	-- the release version stamp runs only on a tag; its tests (lint job) run on every change
	"scripts/stamp-version*",
	"scripts/install.ps1",
	"scripts/check-neoc.luau",
	"scripts/check-slow.luau",
	"scripts/lute-coverage.luau",
	"scripts/lute-coverage.check.luau",
	"scripts/lute.check.sh",
	-- the PowerShell launcher's completion check and the path rules' unit tests: lint jobs on every change
	"scripts/lute.check.ps1",
	"scripts/tooling.test.luau",
	-- the out-of-workspace lockfile check (lint, every change) and its unit tests; the images workflow lists with it on a
	-- tag, which runs everything anyway
	"scripts/lockfiles.luau",
	-- the Windows release binary's checks (story 036): run by the release workflow, specced by the lint job's features
	"scripts/windows-binary.luau",
	"scripts/lockfiles.test.luau",
	-- its black-box spec (in the lint job) and the step definitions: they drive that script alone
	"scripts/features/steps/lockfiles_steps.luau",
	"scripts/features/lockfiles.feature",
	"STATUS.md",
	-- the packaging proof of concept (decision 041): run by hand, nothing builds or tests it
	"tooling/packaging-poc/*",
}

local KIT = "tooling/module-kit/"
local CONSOLE = "crates/neocloud/console/"
-- What the module kit is built from: a change to either makes the kit's own suite and image relevant.
local KIT_PACKAGES = { "neoc-module", "neoc-module-spec" }
-- Examples are native-module and Luau projects the spec and `neoc`'s module tests build and run.
local EXAMPLES = "examples/"
-- The Lute scoreboard (story 030) and the paired gate (story 037): their scripts, self-checks, fixtures, floor and the pinned Lute that runs
-- them (scripts/lute.sh, scripts/lute.ps1). It runs the `neoc` binary over Lute's own tests, so it runs whenever `neoc`
-- is affected (the Lute crates, `neoc-vm-core` and everything else `neoc` is built from, Lute's checkout included) and
-- when any of its own files change, which select `neoc` so that the job that runs it builds the binary.
local LUTE_SCOREBOARD = { "scripts/lute-tests", "scripts/lute-paired", "scripts/lute-surface", "scripts/lute.sh", "scripts/lute.ps1" }
-- Inputs both executable specs consume that Cargo's graph does not connect to the `neoc` package: the native fixture
-- crate is excluded from the workspace and built by the harness (spec/harness/native.py) for the neoc spec and for the
-- NeoCloud spec's native node. This one is an explicit, documented map: the harness builds it by a path in code, which
-- is not reliably derivable. A new such input is one line here (and a scenario in scripts/features).
local SPEC_FIXTURES = { { "crates/neoc-module/tests/fixture/", { "spec_neoc", "spec_neocloud" } } }
-- Feature files the strict type check reads by path (tooling/neoc-types/tests/strict_luau.rs, story 032): a runtime
-- crate's reach `neoc-types` through the dependency graph, but the CLI's (`crates/neoc/features/`) do not. It reads
-- the examples' scripts too (see EXAMPLES).
local FEATURE_SCRIPTS = { "crates/*/features/*.feature" }
local FEATURE_SCRIPT_CHECK = "neoc-types"

-- The keys of a selection, in the order the script prints them.
local KEYS = {
	"full",
	"reason",
	"docs_only",
	"rust",
	"packages",
	"packages_no_neocloud",
	"cargo_args",
	"cargo_args_no_neocloud",
	"neoc",
	"neocloud",
	"console",
	"kit",
	"images",
	"spec_neoc",
	"spec_neocloud",
	"bench",
	"deps",
	"lute",
	"changed_files",
}
affected.KEYS = KEYS

--- fnmatch's pattern as a Lua pattern: `*` any run, `?` any one character, the rest literal.
local function globToPattern(glob: string): string
	local out = string.gsub(glob, "[%^%$%(%)%%%.%[%]%+%-]", "%%%0")
	out = string.gsub(out, "%*", ".*")
	out = string.gsub(out, "%?", ".")
	return "^" .. out .. "$"
end

local function matches(path: string, patterns: { string }): boolean
	for _, p in patterns do
		if string.match(path, globToPattern(p)) then
			return true
		end
	end
	return false
end

local function startsWithAny(path: string, prefixes: { string }): boolean
	for _, p in prefixes do
		if tooling.startsWith(path, p) then
			return true
		end
	end
	return false
end

local function basename(path: string): string
	return string.match(path, "([^/]*)$") or path
end

--- Python's posixpath.normpath for a relative path.
local function normpath(path: string): string
	local out: { string } = {}
	for _, part in tooling.split(path, "/") do
		if part == "" or part == "." then
			continue
		elseif part == ".." then
			if #out > 0 and out[#out] ~= ".." then
				table.remove(out)
			else
				table.insert(out, "..")
			end
		else
			table.insert(out, part)
		end
	end
	return if #out == 0 then "." else table.concat(out, "/")
end

local function dirname(path: string): string
	return string.match(path, "^(.*)/[^/]*$") or ""
end

local function contains(list: { string }, value: string): boolean
	return table.find(list, value) ~= nil
end

export type Metadata = { workspace_root: string, packages: { { name: string, manifest_path: string, dependencies: { { name: string } } } } }
export type Workspace = {
	names: { string },
	dirs: { [string]: string },
	order: { string },
	reverse: { [string]: { [string]: boolean } },
}

--- The workspace's packages and who depends on whom, from `cargo metadata --no-deps`.
function affected.workspace(metadata: Metadata, rootArg: string?): Workspace
	-- Cargo reports Windows paths with backslashes
	local root = string.gsub(string.gsub(rootArg or metadata.workspace_root, "\\", "/"), "/+$", "") .. "/"
	local members: { [string]: any } = {}
	local order: { string } = {}
	for _, p in metadata.packages do
		members[p.name] = p
		table.insert(order, p.name)
	end
	local names = tooling.keys(members)
	local dirs: { [string]: string } = {}
	for _, name in order do
		local manifest: string = string.gsub(members[name].manifest_path, "\\", "/")
		assert(tooling.startsWith(manifest, root), `{manifest} is outside {root}`)
		local rest = string.sub(manifest, #root + 1)
		-- rsplit("Cargo.toml", 1)[0]: everything before the last "Cargo.toml"
		local cut = 1
		while true do
			local at = string.find(rest, "Cargo.toml", cut, true)
			if not at then
				break
			end
			cut = at + 1
		end
		dirs[name] = string.sub(rest, 1, cut - 2)
	end
	local reverse: { [string]: { [string]: boolean } } = {}
	for name in members do
		reverse[name] = {}
	end
	for _, name in order do
		for _, dep in members[name].dependencies do
			if members[dep.name] ~= nil and dep.name ~= name then
				reverse[dep.name][name] = true
			end
		end
	end
	return { names = names, dirs = dirs, order = order, reverse = reverse }
end

--- The package whose directory holds the file: the deepest one (neocloud-domain, not neocloud).
function affected.owner(ws: Workspace, path: string): string?
	local best: string? = nil
	local bestLen = -1
	for _, name in ws.order do
		local d = ws.dirs[name]
		if d ~= "" and tooling.startsWith(path, d) and #d > bestLen then
			best, bestLen = name, #d
		end
	end
	return best
end

--- Does a Rust source of the file's package embed it (include_str!/include_bytes! with a literal path)?
function affected.embedded(ws: Workspace, path: string, root: string?): boolean
	local base = root or "."
	local owner = affected.owner(ws, path)
	if owner == nil then
		return false
	end
	local folder = ws.dirs[owner]
	local top = if folder == "" then base else `{base}/{folder}`
	for _, rel in tooling.walk(top) do
		if not tooling.endsWith(rel, ".rs") then
			continue
		end
		local text = tooling.read(`{top}/{rel}`)
		if text == nil then
			continue
		end
		local sourceRel = if base == "." then folder .. rel else `{folder}{rel}`
		local sourceDir = dirname(sourceRel)
		for kind, literal in string.gmatch(text, 'include_(%a+)!%(%s*"([^"]+)"%s*%)') do
			if kind == "str" or kind == "bytes" then
				if normpath(`{sourceDir}/{literal}`) == path then
					return true
				end
			end
		end
	end
	return false
end

--- Prose only: no build, test or spec reads it.
function affected.isDocs(ws: Workspace, path: string, root: string?): boolean
	if matches(path, NOT_DOCS) then
		return false
	end
	if matches(path, DOCS) then
		return true
	end
	if not tooling.endsWith(path, ".md") then
		return false
	end
	local owner = affected.owner(ws, path)
	if owner == nil then
		return true -- Markdown outside every package (the repository's own README, AGENTS.md ...)
	end
	local inside = string.sub(path, #ws.dirs[owner] + 1)
	local prose = false
	for _, dir in PACKAGE_PROSE_DIRS do
		if tooling.startsWith(inside, dir) then
			prose = true
		end
	end
	if prose or not tooling.contains(inside, "/") then
		return not affected.embedded(ws, path, root) -- a package's root README is prose unless a source embeds it
	end
	return false -- templates/, console/, fixtures/ ...: an input of the package
end

function affected.dependents(ws: Workspace, changed: { [string]: boolean }): { [string]: boolean }
	local seen: { [string]: boolean } = {}
	local todo: { string } = {}
	for name in changed do
		seen[name] = true
		table.insert(todo, name)
	end
	while #todo > 0 do
		local current = table.remove(todo) :: string
		for dependent in ws.reverse[current] do
			if not seen[dependent] then
				seen[dependent] = true
				table.insert(todo, dependent)
			end
		end
	end
	return seen
end

local function setOf(list: { string }): { [string]: boolean }
	local out = {}
	for _, v in list do
		out[v] = true
	end
	return out
end

--- The selection for a list of changed files (or everything, when fullReason is given).
function affected.select(ws: Workspace, files: { string }, fullReasonArg: string?, root: string?): { [string]: any }
	local fullReason = fullReasonArg
	local changed: { [string]: boolean } = {}
	local flags: { [string]: boolean } = {}
	for _, k in { "console", "kit_path", "images_path", "bench_path", "spec_neoc", "spec_neocloud", "deps", "lute_path" } do
		flags[k] = false
	end
	local docs, other = 0, 0

	local function force(reason: string)
		fullReason = fullReason or reason
	end

	local unique = tooling.keys(setOf(files))
	for _, path in unique do
		local base = basename(path)
		if base == "Cargo.toml" or base == "Cargo.lock" or base == "deny.toml" then
			flags.deps = true
		end
		local product = string.match(path, "^crates/([^/]+)/requirements/index%.md$")
			or string.match(path, "^crates/([^/]+)/requirements/stories/.+$")
		if product then
			-- read by the spec's traceability and by the bench inventory: not prose, even though it is Markdown
			other += 1
			flags[if product == "neocloud" then "spec_neocloud" else "spec_neoc"] = true
			flags.bench_path = true
			continue
		end
		if tooling.startsWith(path, LUTE_ISSUES) then
			-- a `@lute-bug` scenario must cite a file here, and the features suite (a test target of `neoc`) checks that it
			-- is there, so a change to the log is not prose: it runs neoc's features
			other += 1
			changed.neoc = true
			continue
		end
		if affected.isDocs(ws, path, root) then
			docs += 1
			continue
		end
		if matches(path, INERT) then
			docs += 1 -- shipped or advisory files: they run nothing, so a change of only these is "documentation only" too
			continue
		end
		other += 1
		local fixture: { string }? = nil
		for _, entry in SPEC_FIXTURES do
			if fixture == nil and tooling.startsWith(path, entry[1] :: string) then
				fixture = entry[2] :: { string }
			end
		end
		local owner: string?
		if matches(path, FULL) then
			force(`{path} is a shared root`)
		elseif matches(path, IMAGE_FILES) then
			flags.images_path = true
			flags.spec_neoc = flags.spec_neoc or not tooling.startsWith(path, "crates/neocloud/")
			flags.spec_neocloud = true
		elseif matches(path, BENCH) then
			flags.bench_path = true
		elseif tooling.startsWith(path, "spec/") then
			local neoc, cloud = tooling.startsWith(path, "spec/neoc/"), tooling.startsWith(path, "spec/neocloud/")
			flags.spec_neoc = flags.spec_neoc or neoc or not cloud -- the harness and its configuration serve both suites
			flags.spec_neocloud = flags.spec_neocloud or cloud or not neoc
		elseif fixture ~= nil then
			for _, flag in fixture do
				flags[flag] = true
			end
			owner = affected.owner(ws, path)
			if owner ~= nil then
				changed[owner] = true
			end
		elseif tooling.startsWith(path, KIT) then
			flags.kit_path = true
		elseif startsWithAny(path, LUTE_SCOREBOARD) then
			changed.neoc = true
			flags.lute_path = true
		elseif tooling.startsWith(path, EXAMPLES) then
			changed.neoc = true -- neoc's module tests build the Rust examples
			if contains(ws.names, FEATURE_SCRIPT_CHECK) then
				changed[FEATURE_SCRIPT_CHECK] = true -- the strict type check reads the examples' scripts
			end
			flags.spec_neoc = true
			flags.spec_neocloud = true -- both specs bundle, build or deploy them (incl. hash-tool via `example_libs`)
		else
			owner = affected.owner(ws, path)
			if owner ~= nil then
				changed[owner] = true
				flags.console = flags.console or tooling.startsWith(path, CONSOLE)
				if matches(path, FEATURE_SCRIPTS) and contains(ws.names, FEATURE_SCRIPT_CHECK) then
					changed[FEATURE_SCRIPT_CHECK] = true
				end
			else
				force(`{path} is not mapped to a package, a product or a documentation path`)
			end
		end
	end

	local full = fullReason ~= nil
	local affectedSet: { [string]: boolean }
	if full then
		affectedSet = setOf(ws.names)
	else
		affectedSet = affected.dependents(ws, changed)
	end
	local neoc, neocloud = affectedSet.neoc == true, affectedSet.neocloud == true
	local kit = full or flags.kit_path
	for _, p in KIT_PACKAGES do
		kit = kit or affectedSet[p] == true
	end
	local images = full or flags.images_path or kit or neoc or neocloud
	local packages = tooling.keys(affectedSet)
	local cloud: { string } = {}
	for _, p in ws.names do -- built for Linux and macOS only: Windows leaves them out
		if tooling.startsWith(p, "neocloud") then
			table.insert(cloud, p)
		end
	end
	local args: { string } = {}
	local argsNoCloud: { string } = {}
	local noCloud: { string } = {}
	for _, p in packages do
		table.insert(args, `-p {p}`)
		if not contains(cloud, p) then
			table.insert(argsNoCloud, `-p {p}`)
			table.insert(noCloud, p)
		end
	end
	-- empty means "nothing to run": never run cargo bare
	local cargo = if full then "--workspace" else table.concat(args, " ")
	local cargoNoCloud: string
	if full then
		local parts = { "--workspace" }
		for _, p in cloud do
			table.insert(parts, `--exclude {p}`)
		end
		cargoNoCloud = tooling.trim(table.concat(parts, " "))
	else
		cargoNoCloud = table.concat(argsNoCloud, " ")
	end
	local reason = fullReason
	if reason == nil then
		reason = if #files == 0
			then "no change"
			elseif other == 0 then "documentation only"
			else "selected by dependency and path"
	end
	return {
		full = full,
		reason = reason,
		docs_only = #files > 0 and other == 0 and not full,
		rust = #packages > 0,
		packages = packages,
		packages_no_neocloud = noCloud,
		cargo_args = cargo,
		cargo_args_no_neocloud = cargoNoCloud,
		neoc = neoc,
		neocloud = neocloud,
		console = full or flags.console,
		kit = kit,
		images = images,
		spec_neoc = full or flags.spec_neoc or neoc,
		spec_neocloud = full or flags.spec_neocloud or neocloud,
		bench = full or flags.bench_path or neoc or neocloud,
		deps = full or flags.deps,
		lute = full or flags.lute_path or neoc,
		changed_files = #unique,
	}
end

--- The changed files, or nil when the base cannot be resolved (new branch, force push, first push).
function affected.gitFiles(base: string, head: string, mergeBase: boolean): { string }?
	if base == "" or string.match(base, "^0+$") then
		return nil
	end
	for _, ref in { base, head } do
		if not tooling.run({ "git", "cat-file", "-e", `{ref}^\{commit}` }).ok then
			return nil
		end
	end
	local spec = if mergeBase then { `{base}...{head}` } else { base, head }
	-- git writes the list to a file of its own (`--output`), read after git exits: a pipe Lute closes early could cut it short
	-- without anything to show it
	local folder = tooling.mktemp("affected")
	local file = `{folder}/diff.txt`
	local argv = { "git", "diff", "--name-only", "--no-renames", `--output={file}` }
	for _, s in spec do
		table.insert(argv, s)
	end
	local out = tooling.run(argv)
	local text = if out.ok then tooling.read(file) else nil
	tooling.rmrf(folder)
	if out.ok and text == nil then
		error("git diff exited successfully but wrote no output file")
	end
	if text ~= nil then
		return tooling.lines(text)
	end
	return nil
end

--- A string as Python's json.dumps writes it (ASCII only).
local function quote(text: string): string
	local out = { '"' }
	for _, cp in utf8.codes(text) do
		local c = utf8.char(cp)
		if c == '"' then
			table.insert(out, '\\"')
		elseif c == "\\" then
			table.insert(out, "\\\\")
		elseif c == "\n" then
			table.insert(out, "\\n")
		elseif c == "\r" then
			table.insert(out, "\\r")
		elseif c == "\t" then
			table.insert(out, "\\t")
		elseif c == "\b" then
			table.insert(out, "\\b")
		elseif c == "\f" then
			table.insert(out, "\\f")
		elseif cp < 32 or cp > 126 then
			if cp > 0xFFFF then
				local v = cp - 0x10000
				table.insert(out, string.format("\\u%04x\\u%04x", 0xD800 + bit32.rshift(v, 10), 0xDC00 + bit32.band(v, 0x3FF)))
			else
				table.insert(out, string.format("\\u%04x", cp))
			end
		else
			table.insert(out, c)
		end
	end
	table.insert(out, '"')
	return table.concat(out)
end

--- The result as Python's `json.dumps(result, indent=2)` writes it, keys in the selector's order.
function affected.dump(result: { [string]: any }): string
	local lines = { "{" }
	for i, key in KEYS do
		local value = result[key]
		local comma = if i < #KEYS then "," else ""
		if typeof(value) == "table" then
			if #value == 0 then
				table.insert(lines, `  "{key}": []{comma}`)
			else
				table.insert(lines, `  "{key}": [`)
				for j, item in value do
					table.insert(lines, `    {quote(item)}{if j < #value then "," else ""}`)
				end
				table.insert(lines, `  ]{comma}`)
			end
		elseif typeof(value) == "string" then
			table.insert(lines, `  "{key}": {quote(value)}{comma}`)
		else
			table.insert(lines, `  "{key}": {tostring(value)}{comma}`)
		end
	end
	table.insert(lines, "}")
	return table.concat(lines, "\n")
end

--- The `key=value` lines a workflow reads (lists also as `key_json=[...]`).
function affected.asGithub(result: { [string]: any }): { string }
	local lines = {}
	for _, key in KEYS do
		local value = result[key]
		if typeof(value) == "boolean" then
			value = if value then "true" else "false"
		elseif typeof(value) == "table" then
			local quoted = {}
			for _, item in value do
				table.insert(quoted, quote(item))
			end
			table.insert(lines, `{key}_json=[{table.concat(quoted, ", ")}]`)
			value = table.concat(value, " ")
		end
		table.insert(lines, `{key}={value}`)
	end
	return lines
end

--- Python's repr of a plain string.
local function repr(text: string): string
	if tooling.contains(text, "'") and not tooling.contains(text, '"') then
		return `"{text}"`
	end
	return `'{(string.gsub(text, "'", "\\'"))}'`
end

local USAGE = "usage: affected.luau [-h] [--base BASE] [--head HEAD] [--merge-base] [--full-reason FULL_REASON]\n"
	.. "                   [--files-from FILES_FROM] [--metadata METADATA] [--github-output GITHUB_OUTPUT]"

local function cargoMetadata(): Metadata
	local out = tooling.run({ "cargo", "metadata", "--format-version", "1", "--no-deps", "--offline" })
	if not out.ok then
		error(`Command 'cargo metadata' failed:\n{out.stderr}`)
	end
	return json.deserialize(out.stdout) :: any
end

function affected.main(): number
	local args: { [string]: any } = { base = "", head = "HEAD", merge_base = false }
	local valued = {
		["--base"] = "base",
		["--head"] = "head",
		["--full-reason"] = "full_reason",
		["--files-from"] = "files_from",
		["--metadata"] = "metadata",
		["--github-output"] = "github_output",
	}
	local argv = process.args
	local i = 2
	while argv[i] ~= nil do
		local arg = argv[i]
		local name, inline = string.match(arg, "^(%-%-[%w-]+)=(.*)$")
		name = name or arg
		if arg == "-h" or arg == "--help" then
			print(USAGE)
			return 0
		elseif name == "--merge-base" and inline == nil then
			args.merge_base = true
		elseif valued[name] ~= nil then
			local value = inline
			if value == nil then
				i += 1
				value = argv[i]
				if value == nil then
					tooling.eprint(`{USAGE}\naffected.luau: error: argument {name}: expected one argument`)
					return 2
				end
			end
			args[valued[name]] = value
		else
			tooling.eprint(`{USAGE}\naffected.luau: error: unrecognized arguments: {arg}`)
			return 2
		end
		i += 1
	end

	local metadata: Metadata
	if args.metadata then
		metadata = json.deserialize(tooling.read(args.metadata) or error(`cannot read {args.metadata}`)) :: any
	else
		metadata = cargoMetadata()
	end
	local ws = affected.workspace(metadata)

	local reason: string? = args.full_reason
	if reason == "" then
		reason = nil
	end
	local files: { string } = {}
	if reason == nil then
		if args.files_from then
			for _, line in tooling.lines(tooling.read(args.files_from) or error(`cannot read {args.files_from}`)) do
				local trimmed = tooling.trim(line)
				if trimmed ~= "" then
					table.insert(files, trimmed)
				end
			end
		else
			local listed = affected.gitFiles(args.base, args.head, args.merge_base)
			if listed == nil then
				reason = `the diff base {repr(if args.base ~= "" then args.base else "(none)")} is unknown`
			else
				files = listed
			end
		end
	end
	local result = affected.select(ws, files, reason)

	print(affected.dump(result))
	if args.github_output then
		local existing = tooling.read(args.github_output) or ""
		tooling.writeFile(args.github_output, existing .. table.concat(affected.asGithub(result), "\n") .. "\n")
	end
	return 0
end

if tooling.isMain("affected.luau") then
	tooling.guard(affected.main)
end

return affected

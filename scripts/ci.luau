-- Every CI job's steps, in one place: the workflows check out, start the CI image (tooling/ci/run.sh) and call this; a
-- person runs the very same thing before pushing (decision 042, crates/neoc/requirements/decisions/042-*.md).
--
--   scripts/ci.luau <job> [options]              one job: lint, deny, workflow-lint, test, changed-features, images,
--                                                spec, features, native-arm64, stamp
--   scripts/ci.luau --affected [options]         every job this change selects, cheapest first; stops at the first failure
--   scripts/ci.luau image-tag                    the CI image's tag: a hash of its build context
--   scripts/ci.luau --receipt-markdown [FILE...] the receipts as the pull request's "Ran locally" section
--   scripts/ci.luau --list                       the jobs, in the order --affected runs them
--
-- Options:
--   --base <ref>                 select against this base (merge base with HEAD; default origin/main)
--   --full                       run everything the job has
--   --receipt <file>             where to write the receipt (default target/ci/receipt[-<job>].json)
--   --clean-workspace-crates     drop the workspace crates' artifacts first (CI, after restoring a cache of target/)
--   --image <neoc|neocloud|neoc-module-kit>   (images) the image to build; repeatable; default all three
--   --prebuilt                   the workflow built the images (with GitHub's layer cache): skip the builds
--
-- What runs: the selection of scripts/affected.luau. In CI it comes from the `changes` job, as the JSON of its outputs in
-- NEOC_CI_SELECTION; anywhere else this script runs the selector itself (`--base`, default origin/main, or `--full`).
-- A step that is not selected is recorded as skipped, with the reason. Every run writes a receipt: the commit, the
-- selection, and each step with its result (pass, fail, skipped with the reason, or not run after a failure).
--
-- Platforms: the Linux jobs run in the CI image (tooling/ci/Dockerfile), which holds every tool they use; under Git Bash
-- they refuse, naming WSL and the image. `test` also runs on a Windows or macOS host, and `native-arm64` and the arm64
-- `images` on an arm64 Linux host, with only rust-toolchain.toml and the Lute launchers for tools.
--
-- This file is also a module (scripts/ci.test.luau requires it): it runs only when it is the script Lute was asked to run.

local json = require("@std/json")
local process = require("@lute/process")
local system = require("@lute/system")
local task = require("@lute/task")
local affected = require("./affected")
local tooling = require("./tooling")

local ci = {}

-- What every command this script runs gets, on every host: warnings are errors (the workspace's CI policy) and cargo
-- writes in colour. A step's own env is added on top.
ci.ENV = { RUSTFLAGS = "-D warnings", CARGO_TERM_COLOR = "always" }

local function exec(argv: { string }, options: tooling.Options?): tooling.Result
	local o: { [string]: any } = {}
	for k, v in (options or {}) :: any do
		o[k] = v
	end
	local env: { [string]: string } = {}
	for k, v in ci.ENV do
		env[k] = v
	end
	for k, v in o.env or {} do
		env[k] = v
	end
	o.env = env
	return tooling.run(argv, o :: any)
end

-- The jobs, in the order --affected runs them: cheapest first, so a run fails as early as it can.
ci.ORDER = { "lint", "deny", "workflow-lint", "test", "changed-features", "images", "spec", "features" }
-- Jobs that only CI's own runners have: run by hand where the hardware is, listed as not run otherwise.
ci.LANES = {
	{ job = "test", platform = "windows", name = "test (windows-latest)", why = "needs a Windows host: run `scripts/ci.luau test` there" },
	{ job = "test", platform = "macos", name = "test (macos-latest)", why = "needs a Mac: review cfg(target_os = \"macos\") and path code by hand" },
	{ job = "native-arm64", platform = "linux-aarch64", name = "test (native linux arm64)", why = "needs a native linux/arm64 host" },
	{ job = "images", platform = "linux-aarch64", name = "image:<name> (arm64)", why = "needs a native linux/arm64 host (or QEMU)" },
}

local BOOLEANS = {
	"full", "docs_only", "rust", "neoc", "neocloud", "console", "kit", "images", "spec_neoc", "spec_neocloud", "bench", "deps", "lute",
}

export type Selection = {
	full: boolean,
	reason: string,
	rust: boolean,
	cargo_args: string,
	cargo_args_no_neocloud: string,
	neoc: boolean,
	neocloud: boolean,
	console: boolean,
	kit: boolean,
	images: boolean,
	spec_neoc: boolean,
	spec_neocloud: boolean,
	deps: boolean,
	lute: boolean,
	-- the changed files, when this run listed them (not in CI); nil on a full run
	files: { string }?,
}

export type Step = {
	job: string,
	name: string,
	-- a command, or a function that returns whether it passed
	argv: { string }?,
	fn: (() -> boolean)?,
	env: { [string]: string }?,
	cwd: string?,
	-- why the step does not run; nil when it does
	skip: string?,
	-- runs even after an earlier step failed (a check that nothing was left behind)
	always: boolean?,
	-- attempts, for a step that downloads (default 1)
	attempts: number?,
}

export type Result = { job: string, step: string, status: string, reason: string?, seconds: number? }

export type Context = {
	-- a suffix for the image tags this run builds locally (nil: the fixed tags, which the workflow builds in CI)
	runId: string?,
	root: string,
	platform: string, -- linux, windows or macos
	arch: string, -- x86_64 or aarch64
	image: boolean, -- inside the CI image
	clean: boolean,
	prebuilt: boolean, -- the workflow built the images
	images: { string }?,
	env: { [string]: string? },
}

--- A selection from the `changes` job's outputs (strings, as GitHub gives them) or from affected.select (booleans).
function ci.fromOutputs(outputs: { [string]: any }): Selection
	local out: { [string]: any } = {}
	for _, key in BOOLEANS do
		local v = outputs[key]
		out[key] = v == true or v == "true"
	end
	out.reason = tostring(outputs.reason or "")
	out.cargo_args = tostring(outputs.cargo_args or "")
	out.cargo_args_no_neocloud = tostring(outputs.cargo_args_no_neocloud or "")
	out.files = outputs.files
	return out :: any
end

--- The words of a `-p a -p b` list.
function ci.words(text: string): { string }
	local out = {}
	for word in string.gmatch(text, "%S+") do
		table.insert(out, word)
	end
	return out
end

local function concat(...: { string }): { string }
	local out = {}
	for _, list in { ... } do
		for _, v in list do
			table.insert(out, v)
		end
	end
	return out
end

--- The argv that runs a Luau script of the repository on the pinned Lute, through the platform's launcher (which adds
--- the completion check to the gate scripts).
function ci.lute(ctx: Context, ...: string): { string }
	local launcher = if ctx.platform == "windows"
		then { "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "scripts/lute.ps1" }
		else { "sh", "scripts/lute.sh" }
	return concat(launcher, { ... })
end

local function step(ctx: Context, job: string, name: string, spec: { [string]: any }): Step
	local s: { [string]: any } = { job = job, name = name }
	for k, v in spec do
		s[k] = v
	end
	return s :: any
end

-- The CUCUMBER tags each host leaves out: Docker only on Linux, the pinned Lute everywhere but Windows, luau-lsp only
-- in the CI image.
function ci.featureTags(platform: string, image: boolean): string?
	if platform == "windows" then
		return "not @needs-docker and not @needs-lute and not @needs-luau-lsp"
	elseif platform == "macos" then
		return "not @needs-docker and not @needs-luau-lsp"
	elseif not image then
		return "not @needs-luau-lsp"
	end
	return nil
end

-- `cargo clean -p <every workspace crate>`: only third-party artifacts survive a restored cache of target/ (#107).
local function cleanWorkspaceCrates(ctx: Context): boolean
	local listed = exec({ "cargo", "tree", "--workspace", "--depth", "0", "--prefix", "none" }, { cwd = ctx.root })
	if not listed.ok then
		tooling.eprint(listed.stderr)
		return false
	end
	local argv = { "cargo", "clean" }
	for _, line in tooling.lines(listed.stdout) do
		local crate = string.match(line, "^(%S+)")
		if crate then
			table.insert(argv, "-p")
			table.insert(argv, crate)
		end
	end
	if #argv == 2 then
		tooling.eprint("cargo tree listed no workspace crate")
		return false
	end
	return exec(argv, { cwd = ctx.root, stdio = "inherit" }).ok
end

local RUST = { RUSTFLAGS = "-D warnings" }

--- lint: the toolchain pin, the tooling's own tests and checks, ruff over spec/, and rustfmt and clippy over the
--- affected packages.
function ci.lint(sel: Selection, ctx: Context): { Step }
	local J = "lint"
	local function lute(name: string, ...: string): Step
		return step(ctx, J, name, { argv = ci.lute(ctx, "run", ...) })
	end
	local noRust = if sel.cargo_args == "" then "no Rust package is affected" else nil
	local inventory = `{ctx.root}/target/ci/feature-inventory`
	local steps = {
		step(ctx, J, "cargo fmt --check", { argv = { "cargo", "fmt", "--check" }, skip = noRust }),
		lute("toolchain pin sites agree", "scripts/check-toolchain-pin.luau"),
		lute("the change selector's tests", "scripts/affected.test.luau"),
		lute("the CI script's tests", "scripts/ci.test.luau"),
		lute("the lockfile check's tests", "scripts/lockfiles.test.luau"),
		lute("the paired gate's tests", "scripts/lute-paired.test.luau"),
		lute("the tooling's path rules", "scripts/tooling.test.luau"),
		step(ctx, J, "the PowerShell launcher's completion check", { argv = { "pwsh", "-NoProfile", "-File", "scripts/lute.check.ps1" } }),
		lute("the release version stamp's tests", "scripts/stamp-version.test.luau"),
		lute("the installer's macOS paths", "scripts/install.check.luau"),
		lute("the feature inventory's tests", "crates/neocloud/benchmarks/features/test_bench.luau"),
		step(ctx, J, "the feature inventory against the product requirements", {
			fn = function(): boolean
				tooling.rmrf(inventory)
				return exec(
					ci.lute(ctx, "run", "crates/neocloud/benchmarks/features/bench.luau", "validate", "--out", inventory),
					{ cwd = ctx.root, stdio = "inherit" }
				).ok
			end,
		}),
		lute("the coverage script's rules", "scripts/lute-coverage.check.luau"),
		step(ctx, J, "the launcher's completion check", { argv = { "scripts/lute.check.sh" } }),
		lute("out-of-workspace lockfiles record the workspace version", "scripts/lockfiles.luau", "check"),
		lute("the selector's and lockfile check's specs (Gherkin)", "scripts/gherkin.luau"),
		step(ctx, J, "ruff (pyflakes rules) over spec/", { argv = { "ruff", "check", "--select", "F", "spec" } }),
	}
	if ctx.clean then
		table.insert(steps, step(ctx, J, "clean workspace crates", { skip = noRust, fn = function()
			return cleanWorkspaceCrates(ctx)
		end }))
	end
	table.insert(steps, step(ctx, J, "cargo clippy --all-targets", {
		argv = concat({ "cargo", "clippy", "--all-targets" }, ci.words(sel.cargo_args)),
		env = RUST,
		skip = noRust,
	}))
	return steps
end

--- deny: the whole deny.toml policy. The advisory database is fetched fresh on every run (a stale one hides advisories),
--- with retries, then checked offline.
function ci.deny(sel: Selection, ctx: Context): { Step }
	local skip = if sel.deps then nil else "no manifest, lock file or deny.toml changed"
	return {
		step(ctx, "deny", "fetch the advisory database", { argv = { "cargo-deny", "fetch" }, attempts = 3, skip = skip }),
		step(ctx, "deny", "cargo-deny check", { argv = { "cargo-deny", "--offline", "check" }, skip = skip }),
	}
end

--- workflow-lint: actionlint over every workflow, and the workflows' own Python contracts.
function ci.workflowLint(sel: Selection, ctx: Context): { Step }
	local touched = sel.full
	for _, f in sel.files or {} do
		touched = touched or tooling.startsWith(f, ".github/") or tooling.startsWith(f, "scripts/native-module-")
	end
	local skip = if touched then nil else "no workflow changed"
	return {
		step(ctx, "workflow-lint", "actionlint", { argv = { "actionlint", "-color" }, skip = skip }),
		step(ctx, "workflow-lint", "native module metrics publisher", { argv = { "python3", "-I", "scripts/native-module-metrics.test.py" }, skip = skip }),
		step(ctx, "workflow-lint", "native module release health contract", {
			argv = { "python3", "-I", "scripts/native-module-release-health.test.py" },
			skip = skip,
		}),
	}
end

-- Applies a patch, runs `body`, and takes the patch back out, whatever happened, with the Cargo.lock the build under it
-- rewrote: a local run leaves the checkout as it was.
local function withPatch(ctx: Context, patch: string, body: () -> boolean): boolean
	local lock = `{ctx.root}/Cargo.lock`
	local locked = tooling.read(lock)
	if not exec({ "git", "apply", patch }, { cwd = ctx.root, stdio = "inherit" }).ok then
		return false
	end
	local ok, passed = pcall(body)
	local reverted = exec({ "git", "apply", "-R", patch }, { cwd = ctx.root, stdio = "inherit" }).ok
	if locked then
		tooling.writeFile(lock, locked)
	end
	if not ok then
		error(passed)
	end
	return passed and reverted
end

--- The spec's local nodes start in a scrubbed environment (no NEOCLOUD_*, no GITHUB_TOKEN) and look for the Postgres
--- server in `$HOME/.neocloud/postgres-server`: on a fresh runner each would download it anonymously, which GitHub rate
--- limits. In the CI image that folder is made a link to the image's server (NEOCLOUD_POSTGRES_DIR), so none downloads;
--- the test that exercises the download gives its node an empty folder of its own. A folder already there is left alone.
function ci.seedPostgresHome(ctx: Context): boolean
	local server, home = ctx.env.NEOCLOUD_POSTGRES_DIR, ctx.env.HOME
	if server == nil or server == "" or home == nil or home == "" then
		return true
	end
	local cache = `{home}/.neocloud/postgres-server`
	if tooling.exists(cache) then
		return true
	end
	return exec({ "mkdir", "-p", `{home}/.neocloud` }).ok and exec({ "ln", "-s", server, cache }, { stdio = "inherit" }).ok
end

-- Windows only: whether this account can create file and directory symlinks (the fs tests' symlink case needs it).
local function symlinkProbe(): boolean
	local script = [[
$ErrorActionPreference = 'Stop'
$probe = Join-Path ([IO.Path]::GetTempPath()) ('symlink-probe-' + [guid]::NewGuid().ToString('N'))
try {
  New-Item -ItemType Directory -Path $probe | Out-Null
  Set-Content -LiteralPath (Join-Path $probe 'target.txt') -Value 'probe'
  New-Item -ItemType Directory -Path (Join-Path $probe 'target-dir') | Out-Null
  New-Item -ItemType SymbolicLink -Path (Join-Path $probe 'file-link') -Target (Join-Path $probe 'target.txt') | Out-Null
  New-Item -ItemType SymbolicLink -Path (Join-Path $probe 'dir-link') -Target (Join-Path $probe 'target-dir') | Out-Null
  if ((Get-Content -LiteralPath (Join-Path $probe 'file-link')) -ne 'probe') { throw 'the file symlink does not read through' }
} finally {
  foreach ($name in 'file-link', 'dir-link', 'target.txt', 'target-dir') { Remove-Item -LiteralPath (Join-Path $probe $name) -Force -ErrorAction SilentlyContinue }
  Remove-Item -LiteralPath $probe -Force -ErrorAction SilentlyContinue
}
]]
	local out = exec({ "powershell", "-NoProfile", "-NonInteractive", "-Command", script })
	if not out.ok then
		tooling.eprint(`this account cannot create a symlink ({tooling.trim(out.stderr)}): it needs SeCreateSymbolicLinkPrivilege, and the fs tests' symlink case fails without it`)
	end
	return out.ok
end

--- test: the affected packages' tests on this host, and on Linux the Lute gates, story 040's fault test and the
--- contributor walkthroughs.
function ci.test(sel: Selection, ctx: Context): { Step }
	local J = "test"
	local args = if ctx.platform == "windows" then sel.cargo_args_no_neocloud else sel.cargo_args
	local noRust = if args == "" then "no Rust package is affected" else nil
	local linux = ctx.platform == "linux"
	local function unless(cond: boolean, why: string): string?
		return noRust or (if cond then nil else why)
	end
	local steps: { Step } = {}
	if not ctx.image then
		-- outside the image the host's rustup installs what rust-toolchain.toml pins
		table.insert(steps, step(ctx, J, "the pinned toolchain", { argv = { "rustup", "show" }, skip = noRust }))
	end
	if ctx.clean then
		table.insert(steps, step(ctx, J, "clean workspace crates", { skip = noRust, fn = function()
			return cleanWorkspaceCrates(ctx)
		end }))
	end
	table.insert(steps, step(ctx, J, "cargo fetch", { argv = { "cargo", "fetch", "--locked" }, attempts = 3, skip = noRust }))
	table.insert(steps, step(ctx, J, "cargo build", { argv = concat({ "cargo", "build" }, ci.words(args)), env = RUST, skip = noRust }))
	-- the launcher's cache, checked in throwaway copies (concurrent first runs, a modified binary, an unwritable .tools),
	-- all installing from one copy of the pinned zip
	table.insert(steps, step(ctx, J, "the pinned Lute and its cache", {
		skip = unless(ctx.platform ~= "windows" and sel.lute, if ctx.platform == "windows" then "Linux and macOS only" else "the Lute gates are not affected"),
		fn = function(): boolean
			local archive = exec({ "sh", "scripts/lute.sh", "--archive" }, { cwd = ctx.root })
			if not archive.ok then
				tooling.eprint(archive.stderr)
				return false
			end
			local env = { LUTE_ARCHIVE = tooling.trim(archive.stdout) }
			return exec({ "sh", "scripts/lute.sh", "--version" }, { cwd = ctx.root, env = env, stdio = "inherit" }).ok
				and exec(ci.lute(ctx, "run", "scripts/lute-tests.cache-check.luau"), { cwd = ctx.root, env = env, stdio = "inherit" }).ok
		end,
	}))
	local env: { [string]: string } = { RUSTFLAGS = "-D warnings", NEOC_FEATURES_SELFCHECK = "1" }
	local tags = ci.featureTags(ctx.platform, ctx.image)
	if tags then
		env.CUCUMBER_FILTER_TAGS = tags
	end
	if linux and ctx.image then
		-- the image has luau-lsp: the strict type checks fail, not skip, without it
		env.NEOC_REQUIRE_LUAU_LSP = "1"
	end
	table.insert(steps, step(ctx, J, "cargo test (affected packages)", {
		argv = concat({ "cargo", "test", "--no-fail-fast" }, ci.words(args)),
		env = env,
		skip = noRust,
	}))
	table.insert(steps, step(ctx, J, "package installs recover after filesystem faults (story 040)", {
		skip = unless(linux and sel.neoc, if linux then "neoc is not affected" else "Linux only"),
		env = RUST,
		fn = function(): boolean
			local feature = `{ctx.root}/crates/neoc/tests/qualification/040-install-filesystem-faults.feature`
			if not exec({ "cargo", "test", "-p", "neoc", "--test", "features", "--", "--input", feature }, { cwd = ctx.root, env = RUST, stdio = "inherit" }).ok then
				return false
			end
			local out = exec(
				{ "cargo", "test", "-p", "neoc", "--bin", "neoc", "--", "--ignored", "filesystem_faults_preserve_recoverable_data" },
				{ cwd = ctx.root, env = RUST }
			)
			print(out.stdout)
			tooling.eprint(out.stderr)
			return out.ok and tooling.contains(out.stdout, "test result: ok. 1 passed; 0 failed; 0 ignored;")
		end,
	}))
	local luteGate = unless(linux and sel.lute, if linux then "the Lute gates are not affected" else "Linux only")
	table.insert(steps, step(ctx, J, "Lute scoreboard self-check (story 030)", { argv = ci.lute(ctx, "run", "scripts/lute-tests.check.luau"), skip = luteGate }))
	table.insert(steps, step(ctx, J, "Lute scoreboard (story 030)", {
		skip = luteGate,
		fn = function(): boolean
			local floor = tooling.trim(tooling.read(`{ctx.root}/scripts/lute-tests.floor`) or "")
			return exec(ci.lute(ctx, "run", "scripts/lute-tests.luau", "--at-least", floor), { cwd = ctx.root, stdio = "inherit" }).ok
		end,
	}))
	if ctx.platform == "windows" then
		-- nothing is excused on Windows: a runner without the symlink privilege fails the fs symlink case, and the probe says why
		table.insert(steps, step(ctx, J, "Lute and neoc paired suites (story 037, Windows)", {
			skip = unless(sel.lute, "the Lute gates are not affected"),
			fn = function(): boolean
				local symlinks = symlinkProbe()
				local ok = exec(ci.lute(ctx, "run", "scripts/lute-paired.luau"), { cwd = ctx.root, stdio = "inherit" }).ok
				return ok and symlinks
			end,
		}))
	else
		table.insert(steps, step(ctx, J, "Lute and neoc paired suites (story 037)", { argv = ci.lute(ctx, "run", "scripts/lute-paired.luau"), skip = luteGate }))
	end
	-- the contributor walkthroughs, last: each example changes the runtime it builds
	local walkCloud = unless(linux and sel.neocloud, if linux then "neocloud is not affected" else "Linux only")
	local karate = { KARATE_CACHE = `{ctx.env.HOME or ctx.root}/.neocloud` }
	table.insert(steps, step(ctx, J, "an embedded node runs the local package and app workflows", {
		skip = walkCloud,
		fn = function(): boolean
			if not ci.seedPostgresHome(ctx) then
				return false
			end
			return exec({
				"bash", "crates/neocloud/features/run.sh",
				"crates/neocloud/features/041-install-by-name.feature", "crates/neocloud/features/043-develop-and-publish-an-app.feature",
			}, { cwd = ctx.root, env = karate, stdio = "inherit" }).ok
				and exec(
					ci.lute(ctx, "run", "spec/run.luau", "neocloud", "--file", "test_001_one_node", "--file", "test_041", "--file", "test_043"),
					{ cwd = ctx.root, env = { NEOCLOUD_SPEC_COLD_EMBEDDED = "1" }, stdio = "inherit" }
				).ok
		end,
	}))
	table.insert(steps, step(ctx, J, "the reference NeoCloud module builds and is granted", {
		skip = walkCloud,
		fn = function(): boolean
			return withPatch(ctx, "crates/neocloud/contributor-template/greeting.patch", function()
				return exec({ "bash", "crates/neocloud/features/run.sh", "crates/neocloud/contributor-template/greeting.feature" }, {
					cwd = ctx.root,
					env = karate,
					stdio = "inherit",
				}).ok
			end)
		end,
	}))
	table.insert(steps, step(ctx, J, "the reference neoc module builds and is granted", {
		skip = unless(linux and sel.neoc, if linux then "neoc is not affected" else "Linux only"),
		fn = function(): boolean
			return withPatch(ctx, "crates/neoc/contributor-template/greeting.patch", function()
				local feature = `{ctx.root}/crates/neoc/contributor-template/greeting.feature`
				return exec({ "cargo", "test", "-p", "neoc", "--test", "features", "--", "--input", feature }, {
					cwd = ctx.root,
					env = RUST,
					stdio = "inherit",
				}).ok
			end)
		end,
	}))
	return steps
end

-- Runs argv, prints what it wrote, and returns its result: for a step that must also read the output.
local function echoed(argv: { string }, opts: tooling.Options?): tooling.Result
	local out = exec(argv, opts)
	if out.stdout ~= "" then
		print((string.gsub(out.stdout, "\n$", "")))
	end
	if out.stderr ~= "" then
		tooling.eprint((string.gsub(out.stderr, "\n$", "")))
	end
	return out
end

--- native-arm64: story 034's sealed archive with a native library and story 040's published packages, on a real
--- linux/arm64 host. `cargo test -- --exact` passes silently when its filter matches nothing, so discovery is checked
--- first and the result line after; the host and what ran are proved aarch64.
function ci.nativeArm64(sel: Selection, ctx: Context): { Step }
	local J = "native-arm64"
	local TEST = "a_sealed_app_with_a_native_library_is_the_same_bytes_and_runs_from_nothing_but_the_archive"
	local skip = if sel.neoc or tooling.contains(sel.cargo_args .. " ", "-p neoc-module ") then nil else "neither neoc nor neoc-module is affected"
	local steps = {
		step(ctx, J, "the pinned toolchain", { argv = { "rustup", "show" }, skip = skip }),
		step(ctx, J, "the host is linux/aarch64", {
			skip = skip,
			fn = function(): boolean
				local host = string.match(exec({ "rustc", "-vV" }).stdout, "host: (%S+)")
				print(`kernel: {ctx.arch}; rustc host: {host}`)
				return ctx.platform == "linux" and ctx.arch == "aarch64" and host == "aarch64-unknown-linux-gnu"
			end,
		}),
	}
	if ctx.clean then
		table.insert(steps, step(ctx, J, "clean workspace crates", { skip = skip, fn = function()
			return cleanWorkspaceCrates(ctx)
		end }))
	end
	table.insert(steps, step(ctx, J, "the test exists and is not filtered out", {
		skip = skip,
		fn = function(): boolean
			if not exec({ "cargo", "test", "-p", "neoc", "--test", "modules", "--no-run" }, { cwd = ctx.root, stdio = "inherit" }).ok then
				return false
			end
			local listed = echoed({ "cargo", "test", "-p", "neoc", "--test", "modules", "--", "--exact", "--list" }, { cwd = ctx.root })
			local count = 0
			for _, line in tooling.lines(listed.stdout) do
				if line == `{TEST}: test` then
					count += 1
				end
			end
			return listed.ok and count == 1
		end,
	}))
	table.insert(steps, step(ctx, J, "sealed archive with a native library", {
		skip = skip,
		fn = function(): boolean
			local out = echoed({ "cargo", "test", "-p", "neoc", "--test", "modules", "--", "--exact", TEST }, { cwd = ctx.root })
			local text = out.stdout
			return out.ok
				and string.find(text, "\nrunning 1 test\n", 1, true) ~= nil
				and string.find(text, `\ntest {TEST} ... ok\n`, 1, true) ~= nil
				and string.match(text, "\ntest result: ok%. 1 passed; 0 failed; 0 ignored; 0 measured; %d+ filtered out;") ~= nil
		end,
	}))
	table.insert(steps, step(ctx, J, "publish, install, run and seal packages on linux/arm64", {
		argv = { "cargo", "test", "-p", "neoc", "--test", "features", "--", "--tags", "@story-040 or (@story-041 and @ac-6)" },
		skip = skip or (if sel.neoc then nil else "neoc is not affected"),
	}))
	table.insert(steps, step(ctx, J, "what ran was aarch64", {
		skip = skip,
		fn = function(): boolean
			for _, file in { "target/debug/neoc", "target/native-fixture/ok/debug/libhello_native.so" } do
				local out = echoed({ "readelf", "-h", file }, { cwd = ctx.root })
				if not out.ok or string.match(out.stdout, "Machine:%s+AArch64") == nil then
					return false
				end
			end
			return true
		end,
	}))
	return steps
end

--- Classifies a changed `.feature` file: the suite that runs it on its own, or why it needs no step of its own here.
function ci.featureSuite(path: string): (string?, string?)
	if not tooling.endsWith(path, ".feature") then
		return nil, nil
	end
	if string.find(path, "/support/", 1, true) or string.find(path, "/contributor-template/", 1, true) then
		return nil, "runs with the suite or patch it supports"
	elseif tooling.startsWith(path, "crates/neocloud/") then
		return "karate", nil
	elseif tooling.startsWith(path, "scripts/features/") then
		return nil, "ran in lint (scripts/gherkin.luau)"
	elseif tooling.startsWith(path, "crates/neoc/") or tooling.startsWith(path, "crates/neoc-vm") then
		return nil, "ran in test (neoc's cucumber suite)"
	elseif tooling.startsWith(path, "tooling/module-kit/") then
		return nil, "runs in the kit image's smoke test (images)"
	end
	return nil, "runs with its crate's cargo tests (test)"
end

--- changed-features: the changed `.feature` files whose suite otherwise runs late (Karate, against a debug neocloud), on
--- their own, before any image is built. Only --affected runs it, with the list of changed files.
function ci.changedFeatures(sel: Selection, ctx: Context): { Step }
	local J = "changed-features"
	if sel.files == nil then
		return { step(ctx, J, "the changed .feature files", { skip = "the changed files are not known (no diff base): every suite runs in full later" }) }
	end
	local karate: { string } = {}
	local steps: { Step } = {}
	for _, f in sel.files :: { string } do
		local suite, why = ci.featureSuite(f)
		if suite == "karate" then
			if tooling.isFile(`{ctx.root}/{f}`) then
				table.insert(karate, f)
			end
		elseif why then
			table.insert(steps, step(ctx, J, f, { skip = why }))
		end
	end
	if #karate > 0 then
		table.insert(steps, 1, step(ctx, J, `Karate: {table.concat(karate, " ")}`, {
			argv = concat({ "bash", "crates/neocloud/features/run.sh" }, karate),
		}))
	end
	if #steps == 0 then
		table.insert(steps, step(ctx, J, "the changed .feature files", { skip = "no .feature file changed" }))
	end
	return steps
end

-- What an image is built from, as the images and spec workflows name it.
ci.DOCKERFILES = { neoc = "Dockerfile", neocloud = "crates/neocloud/Dockerfile", ["neoc-module-kit"] = "tooling/module-kit/Dockerfile" }

--- The tag a locally built image gets: `name:tag-<run>`, so two runs on one engine never retag each other's images;
--- with `--prebuilt` (CI, where the workflow built them) the fixed tag.
function ci.localTag(ctx: Context, ref: string): string
	if ctx.prebuilt or ctx.runId == nil then
		return ref
	end
	return `{ref}-{ctx.runId}`
end

-- Removes the image tags this run gave its local builds (their layers stay cached), after the job, pass or fail.
local function untagStep(ctx: Context, job: string, tags: { string }, skip: string?): Step
	return step(ctx, job, "remove this run's image tags", {
		skip = skip or (if ctx.prebuilt or ctx.runId == nil then "the workflow's own tags" else nil),
		always = true,
		fn = function(): boolean
			exec(concat({ "docker", "image", "rm" }, tags))
			return true
		end,
	})
end

local function revision(ctx: Context): string
	local given = ctx.env.REVISION
	if given and given ~= "" then
		return given
	end
	return tooling.trim(exec({ "git", "rev-parse", "HEAD" }, { cwd = ctx.root }).stdout)
end

local function archName(arch: string): string
	return if arch == "aarch64" then "arm64" else "amd64"
end

export type Build = { dockerfile: string, tag: string?, target: string?, buildArgs: { string }?, platform: string? }

--- The `docker buildx build` argv for one image, into the local Docker (its own layer cache serves a rebuild).
function ci.buildArgv(o: Build): { string }
	local argv = { "docker", "buildx", "build", "-f", o.dockerfile }
	if o.platform then
		argv = concat(argv, { "--platform", o.platform })
	end
	if o.target then
		argv = concat(argv, { "--target", o.target })
	end
	if o.tag then
		argv = concat(argv, { "--load", "-t", o.tag })
	end
	for _, a in o.buildArgs or {} do
		argv = concat(argv, { "--build-arg", a })
	end
	table.insert(argv, ".")
	return argv
end

-- In CI the workflow builds the images itself (docker/build-push-action, which alone can reach GitHub's layer cache, and
-- whose layers the push reuses), from the same Dockerfile with the same arguments; `--prebuilt` says so.
local PREBUILT = "built by the workflow (with GitHub's layer cache)"

--- A step that builds an image, or is skipped because the workflow has (`--prebuilt`).
local function buildStep(ctx: Context, job: string, name: string, skip: string?, o: () -> Build): Step
	return step(ctx, job, name, {
		skip = skip or (if ctx.prebuilt then PREBUILT else nil),
		fn = function(): boolean
			local build = o()
			-- from the CI image (amd64, also on an Apple Silicon Mac) the images it tests are amd64 too, like the binaries it
			-- hands them; on an arm64 host lane they are native
			if ctx.image and build.platform == nil then
				build.platform = "linux/amd64"
			end
			return exec(ci.buildArgv(build), { cwd = ctx.root, stdio = "inherit" }).ok
		end,
	})
end

local function waitHealthy(name: string, tries: number): boolean
	for _ = 1, tries do
		local health = tooling.trim(exec({ "docker", "inspect", "-f", "{{.State.Health.Status}}", name }).stdout)
		if health == "healthy" then
			return true
		end
		if tooling.trim(exec({ "docker", "inspect", "-f", "{{.State.Running}}", name }).stdout) ~= "true" then
			return false
		end
		task.wait(5)
	end
	return false
end

--- images: each image built for this host's architecture and smoke-tested (the images workflow pushes what passes).
function ci.imagesJob(sel: Selection, ctx: Context): { Step }
	local J = "images"
	local skip = if sel.images then nil else "no image is affected"
	local arch = archName(ctx.arch)
	local version = ctx.env.IMAGE_VERSION or "dev"
	local release = ctx.env.RELEASE_TAG or ""
	local steps: { Step } = {}
	local built: { string } = {}
	for _, image in ctx.images or { "neoc", "neocloud", "neoc-module-kit" } do
		local tag = ci.localTag(ctx, `{image}:smoke`)
		table.insert(built, tag)
		table.insert(steps, buildStep(ctx, J, `build {image} ({arch})`, skip, function()
			return {
				dockerfile = ci.DOCKERFILES[image],
				tag = tag,
				buildArgs = { `VERSION={version}`, `REVISION={revision(ctx)}`, `RELEASE_TAG={release}` },
			}
		end))
		if image == "neoc" then
			table.insert(steps, step(ctx, J, "smoke test neoc", {
				skip = skip,
				fn = function(): boolean
					if not exec({ "docker", "run", "--rm", tag, "--version" }, { stdio = "inherit" }).ok then
						return false
					end
					local dir = tooling.mktemp("neoc-smoke")
					tooling.writeFile(`{dir}/main.luau`, 'local t = require("@neoc/time"); print("neoc smoke ok", type(t))\n')
					local ran = echoed({ "docker", "run", "--rm", "-v", `{dir}:/app`, tag, "run", "--allow", "@neoc/time", "main.luau" })
					local refused = exec({ "docker", "run", "--rm", "-v", `{dir}:/app`, tag, "run", "--no-prompt", "main.luau" })
					tooling.rmrf(dir)
					if refused.ok then
						tooling.eprint("a module ran without being allowed")
					end
					return ran.ok and tooling.contains(ran.stdout, "neoc smoke ok") and not refused.ok
				end,
			}))
			table.insert(steps, buildStep(ctx, J, "native modules load into the stripped binary (native-test)", skip, function()
				return { dockerfile = "Dockerfile", target = "native-test" }
			end))
		elseif image == "neocloud" then
			-- the published quick start: a fresh node on an empty volume with no GitHub credentials. Where there is no server
			-- to give it (the arm64 host), its first start downloads Postgres anonymously, which GitHub rate limits now and
			-- then, so a failed start is retried, up to three times, on a fresh container and volume.
			table.insert(steps, step(ctx, J, "smoke test neocloud (the quick start)", {
				skip = skip,
				fn = function(): boolean
					-- in the CI image the node gets the image's Postgres server (a GitHub outage or rate limit cannot fail the
					-- smoke test: the download itself is spec test_001's); on the arm64 host it downloads it, retried below
					local server: { string } = {}
					local staged = ci.stagePostgres(ctx)
					if staged then
						server = { "-v", `{staged}:{staged}:ro`, "-e", `NEOCLOUD_POSTGRES_DIR={staged}` }
					end
					-- the container's ID and a loopback port Docker picks: another run on the same engine never collides with it
					local id: string? = nil
					local function remove()
						if id then
							exec({ "docker", "rm", "-fv", id :: string })
							id = nil
						end
					end
					local healthy, port = false, ""
					for attempt = 1, 3 do
						remove()
						local started = exec(concat({
							"docker", "run", "-d", "-p", "127.0.0.1::8080",
							"-e", "NEOCLOUD_API_TOKEN=smoke-token", "-e", "NEOCLOUD_CLUSTER_KEY=smoke-key",
						}, server, { tag }))
						if started.ok then
							id = tooling.trim(started.stdout)
							healthy = waitHealthy(id :: string, 60)
							if healthy then
								port = string.match(exec({ "docker", "port", id :: string, "8080/tcp" }).stdout, ":(%d+)") or ""
								break
							end
							echoed({ "docker", "logs", id :: string })
						else
							tooling.eprint(started.stderr)
						end
						if attempt < 3 then
							task.wait(attempt * 15)
						end
					end
					local url = `http://127.0.0.1:{port}`
					local ok = healthy
						and port ~= ""
						and exec({
							"docker", "run", "--rm", "--network", "host", "-v", `{ctx.root}/crates/neocloud/examples/hello:/hello:ro`, tag,
							"deploy", "/hello", "--grant-declared", "--url", url, "--token", "smoke-token",
						}, { stdio = "inherit" }).ok
					if ok then
						local page = exec({ "curl", "-fsS", `{url}/apps/hello/` })
						print(string.sub(page.stdout, 1, 300))
						ok = page.ok and #page.stdout > 0
					end
					remove()
					return ok
				end,
			}))
		else
			-- the kit's Lute path runs for real against the pinned Lute on amd64; the published arm64 binaries are not
			-- optimised (the kit refuses them), so arm64 runs without one and reports the Lute bench as NOT MEASURED
			table.insert(steps, step(ctx, J, "smoke test neoc-module-kit", {
				skip = skip,
				fn = function(): boolean
					local env: { [string]: string } = { REVISION = revision(ctx) }
					if arch == "amd64" then
						local lute = exec({ "sh", "scripts/lute.sh", "--path" }, { cwd = ctx.root })
						if not lute.ok then
							return false
						end
						env.KIT_SMOKE_LUTE = tooling.trim(lute.stdout)
					end
					-- the kit runs as root and writes its example's reports into the checkout: what this run made there goes again,
					-- removed by the image itself, so a local checkout keeps no root-owned files
					local out = "tooling/module-kit/example/bench/out"
					local existed = tooling.exists(`{ctx.root}/{out}`)
					local ok = exec({ "bash", "tooling/module-kit/smoke.sh", tag }, { cwd = ctx.root, env = env, stdio = "inherit" }).ok
					if not existed then
						exec({ "docker", "run", "--rm", "-v", `{ctx.root}:/work`, "--entrypoint", "rm", tag, "-rf", `/work/{out}` })
					end
					return ok
				end,
			}))
		end
	end
	table.insert(steps, untagStep(ctx, J, built, skip))
	return steps
end

--- stamp: a release tag's version stamped into Cargo.toml, and the workspace's own packages re-recorded in every
--- lockfile outside it (`cargo build --locked` in them fails otherwise). Runs before the images are built.
function ci.stamp(_sel: Selection, ctx: Context): { Step }
	local J = "stamp"
	local release = ctx.env.RELEASE_TAG or ""
	if release == "" then
		return { step(ctx, J, "stamp the release version", { skip = "not a release tag (RELEASE_TAG is empty)" }) }
	end
	return {
		step(ctx, J, `stamp version {release}`, { argv = ci.lute(ctx, "run", "scripts/stamp-version.luau", release) }),
		step(ctx, J, "refresh path-dependency lockfiles after the stamp", {
			fn = function(): boolean
				local listed = exec(ci.lute(ctx, "run", "scripts/lockfiles.luau", "list"), { cwd = ctx.root })
				local projects = tooling.lines(listed.stdout)
				if not listed.ok or #projects == 0 then
					return false
				end
				for _, project in projects do
					if not exec({ "cargo", "update", "--workspace", "--manifest-path", `{project}/Cargo.toml` }, { cwd = ctx.root, stdio = "inherit" }).ok then
						return false
					end
				end
				return true
			end,
		}),
	}
end

-- Fails when a check's output lists anything: what a run must not leave behind.
local function nothingLeft(argv: { string }, pattern: string, what: string): boolean
	local out = exec(argv)
	for _, line in tooling.lines(out.stdout) do
		if string.match(line, pattern) then
			tooling.eprint(`{what} left behind: {line}`)
			return false
		end
	end
	return out.ok
end

-- Runs argv, streaming its output and appending it to `file` too (a report the workflow uploads); the status is argv's.
local function tee(ctx: Context, argv: { string }, file: string, env: { [string]: string }?, cwd: string?): boolean
	local merged: { [string]: string } = { CI_TEE_FILE = file }
	for k, v in env or {} do
		merged[k] = v
	end
	local command = concat({ "bash", "-c", 'set -o pipefail; "$@" 2>&1 | tee -a "$CI_TEE_FILE"', "tee" }, argv)
	return exec(command, { cwd = cwd or ctx.root, env = merged, stdio = "inherit" }).ok
end

--- spec: the executable requirements against the images built from this commit (amd64): spec/run.luau --target docker
--- for neoc and NeoCloud, and the console's Playwright suite. Each suite counts only with the record the runner writes
--- after its verdict (Lute can exit 0 after an uncaught error).
function ci.spec(sel: Selection, ctx: Context): { Step }
	local J = "spec"
	local any = sel.spec_neoc or sel.spec_neocloud
	local skip = if any then nil else "neither executable spec is affected"
	local cloudSkip = if sel.spec_neocloud then nil else "the NeoCloud spec is not affected"
	local env = {
		NEOC_IMAGE = ci.localTag(ctx, "neoc:spec-ci"),
		NEOCLOUD_IMAGE = ci.localTag(ctx, "neocloud:spec-ci"),
		NEOC_NATIVE_BUILDER_IMAGE = ci.localTag(ctx, "neoc-native-builder:spec-ci"),
	}
	local function suite(name: string, selected: boolean): Step
		return step(ctx, J, `spec/{name} (docker target)`, {
			skip = if selected then nil else `the {name} spec is not affected`,
			fn = function(): boolean
				local receipt = `{ctx.root}/target/ci/spec-receipts-{name}.json`
				tooling.rmrf(receipt)
				if name == "neoc" or not sel.spec_neoc then
					tooling.writeFile(`{ctx.root}/target/ci/spec-report.txt`, "")
				end
				local ran = tee(ctx, ci.lute(ctx, "run", "spec/run.luau", name, "--target", "docker", "--spec-report", "--receipts", receipt), `{ctx.root}/target/ci/spec-report.txt`, env)
				local text = tooling.read(receipt) or ""
				local recorded = tooling.contains(text, '"complete": true') and tooling.contains(text, '"exit": 0')
				if not recorded then
					tooling.eprint(`the {name} suite left no passing record`)
				end
				return ran and recorded
			end,
		})
	end
	return {
		buildStep(ctx, J, "build neoc:spec-ci", skip, function()
			return { dockerfile = "Dockerfile", tag = env.NEOC_IMAGE, buildArgs = { `REVISION={revision(ctx)}` } }
		end),
		buildStep(ctx, J, "build the native-module builder (native-test)", skip, function()
			return { dockerfile = "Dockerfile", target = "native-test", tag = env.NEOC_NATIVE_BUILDER_IMAGE, buildArgs = { `REVISION={revision(ctx)}` } }
		end),
		buildStep(ctx, J, "build neocloud:spec-ci", skip or cloudSkip, function()
			return { dockerfile = "crates/neocloud/Dockerfile", tag = env.NEOCLOUD_IMAGE }
		end),
		suite("neoc", sel.spec_neoc),
		suite("neocloud", sel.spec_neocloud),
		step(ctx, J, "the NeoCloud console (spec/neocloud/ui, Playwright)", {
			skip = cloudSkip,
			fn = function()
				return tee(ctx, { "pytest", "neocloud/ui", "--target", "docker", "--spec-report", "-p", "no:cacheprovider" }, `{ctx.root}/target/ci/spec-report-ui.txt`, env, `{ctx.root}/spec`)
			end,
		}),
		step(ctx, J, "nothing is left behind", {
			skip = skip,
			always = true,
			fn = function()
				return nothingLeft({ "docker", "compose", "ls", "-a" }, "^spec%-", "compose project")
					and nothingLeft({ "docker", "volume", "ls", "-q" }, "^spec%-", "volume")
			end,
		}),
		untagStep(ctx, J, { env.NEOC_IMAGE, env.NEOCLOUD_IMAGE, env.NEOC_NATIVE_BUILDER_IMAGE }, skip),
	}
end

--- Where the features job copies the image's Postgres server (`dir`, holding one folder per version) for the nodes it
--- starts as containers (/tmp is shared): named by the versions in it, so a later image's server is never mistaken for it.
function ci.postgresCopy(dir: string, versions: { string }?): string
	local names = versions
	if names == nil then
		names = {}
		for _, f in tooling.walk(dir) do
			local version = string.match(f, "^([^/]+)/")
			if version and not table.find(names :: { string }, version) then
				table.insert(names :: { string }, version)
			end
		end
	end
	table.sort(names :: { string })
	return `/tmp/neoc-ci-postgres-server-{table.concat(names :: { string }, "-")}`
end

--- Copies the image's Postgres server (NEOCLOUD_POSTGRES_DIR) to ci.postgresCopy's folder in /tmp, once, for a node
--- that runs as a sibling container: its path, or nil outside the image (no server to give).
function ci.stagePostgres(ctx: Context): string?
	local server = ctx.env.NEOCLOUD_POSTGRES_DIR
	if server == nil or server == "" then
		return nil
	end
	local copy = ci.postgresCopy(server)
	if tooling.isDir(copy) then
		return copy
	end
	local staged = `{copy}.{os.time()}`
	local ok = exec({ "cp", "-R", server, staged }, { stdio = "inherit" }).ok
		and exec({ "chmod", "-R", "a+rX", staged }, { stdio = "inherit" }).ok
		and exec({ "mv", "-T", staged, copy }, { stdio = "inherit" }).ok
	return if ok or tooling.isDir(copy) then copy else nil
end

--- features: NeoCloud's Gherkin features (Karate: the API and the console) against the image built here when an image
--- or the NeoCloud spec is affected, else against the debug binary with its console.
function ci.features(sel: Selection, ctx: Context): { Step }
	local J = "features"
	local skip = if sel.neocloud or sel.console or sel.images or sel.spec_neocloud then nil else "neither neocloud, its console, an image nor the NeoCloud spec is affected"
	local imageMode = sel.images or sel.spec_neocloud
	local env: { [string]: string } = {}
	if imageMode then
		env.NEOCLOUD_IMAGE = ci.localTag(ctx, "neocloud:features-ci")
		if (ctx.env.NEOCLOUD_POSTGRES_DIR or "") ~= "" then
			env.NEOCLOUD_POSTGRES_DIR = ci.postgresCopy(ctx.env.NEOCLOUD_POSTGRES_DIR :: string)
		end
	else
		env.NEOCLOUD_BIN = `{ctx.root}/target/debug/neocloud`
	end
	return {
		step(ctx, J, "the launcher's own tests", { argv = { "python3", "-m", "unittest", "discover", "crates/neocloud/features" }, skip = skip }),
		if imageMode
			then buildStep(ctx, J, "build neocloud:features-ci", skip, function()
				return { dockerfile = "crates/neocloud/Dockerfile", tag = env.NEOCLOUD_IMAGE }
			end)
			else step(ctx, J, "build neocloud with its console", { argv = { "cargo", "build", "-p", "neocloud" }, skip = skip }),
		-- the nodes are sibling containers of the CI container: they get the image's Postgres server through a copy in
		-- /tmp, which the engine shares, and run.sh mounts it into each node, so no node downloads it
		step(ctx, J, "the image's Postgres server, for the nodes", {
			skip = skip or (if not imageMode then "the binary's nodes use the image's own" elseif (ctx.env.NEOCLOUD_POSTGRES_DIR or "") == "" then "no Postgres server in this environment (NEOCLOUD_POSTGRES_DIR)" else nil),
			fn = function(): boolean
				return ci.stagePostgres(ctx) ~= nil
			end,
		}),
		step(ctx, J, "Chrome", { argv = { "google-chrome", "--version" }, skip = skip }),
		step(ctx, J, "the features (API and console)", { argv = { "bash", "crates/neocloud/features/run.sh" }, env = env, skip = skip }),
		step(ctx, J, "nothing is left behind", {
			skip = skip or (if imageMode then nil else "the binary's nodes are processes"),
			always = true,
			fn = function()
				return nothingLeft({ "docker", "ps", "-aq", "--filter", "label=neocloud-features=1" }, "%S", "container")
			end,
		}),
		untagStep(ctx, J, { env.NEOCLOUD_IMAGE or "" }, skip or (if imageMode then nil else "no image was built")),
	}
end

ci.JOBS = {
	lint = ci.lint,
	deny = ci.deny,
	["workflow-lint"] = ci.workflowLint,
	test = ci.test,
	["changed-features"] = ci.changedFeatures,
	images = ci.imagesJob,
	spec = ci.spec,
	features = ci.features,
	["native-arm64"] = ci.nativeArm64,
	stamp = ci.stamp,
}
-- What each job needs of its host: Linux (the CI image, or for these two an arm64 Linux host), or any host.
local ANY_HOST = { test = true }
local LINUX_HOST = { ["native-arm64"] = true, images = true, stamp = true }

--- Why this job cannot run on this host, or nil.
function ci.refusal(job: string, ctx: Context): string?
	if ANY_HOST[job] then
		return nil
	end
	if ctx.platform ~= "linux" then
		return `scripts/ci.luau {job} needs Linux: run this in WSL or the CI image (tooling/ci/run.sh scripts/ci.luau {job})`
	end
	if not ctx.image and not LINUX_HOST[job] then
		return `scripts/ci.luau {job} runs in the CI image, which holds its tools: tooling/ci/run.sh scripts/ci.luau {job}`
	end
	return nil
end

-- Execution --------------------------------------------------------------------------------------------------------

export type Runner = (Step) -> boolean

--- Runs one step's command or function, retrying a download (`attempts`) after a short pause.
function ci.runStep(s: Step, root: string, pause: ((number) -> ())?): boolean
	local attempts = s.attempts or 1
	for attempt = 1, attempts do
		local ok: boolean
		if s.fn then
			local called, result = pcall(s.fn)
			if not called then
				tooling.eprint(tostring(result))
			end
			ok = called and result == true
		else
			ok = exec(s.argv :: { string }, { cwd = s.cwd or root, env = s.env, stdio = "inherit" }).ok
		end
		if ok then
			return true
		end
		if attempt < attempts then
			tooling.eprint(`scripts/ci.luau: "{s.name}" failed (attempt {attempt} of {attempts}); retrying`)
			;(pause or task.wait)(attempt * 5)
		end
	end
	return false
end

--- Runs the steps in order and stops at the first failure: the rest are recorded as not run, but a step marked
--- `always` still runs. Returns the results and whether everything that ran passed.
function ci.execute(steps: { Step }, run: Runner, onResult: ((Result) -> ())?): ({ Result }, boolean)
	local results: { Result } = {}
	local failed = false
	for _, s in steps do
		local r: Result
		if s.skip then
			r = { job = s.job, step = s.name, status = "skipped", reason = s.skip }
		elseif failed and not s.always then
			r = { job = s.job, step = s.name, status = "not run", reason = "an earlier step failed" }
		else
			print(`\n::group::{s.job}: {s.name}`)
			local began = os.time()
			local ok = run(s)
			print("::endgroup::")
			r = { job = s.job, step = s.name, status = if ok then "pass" else "fail", seconds = os.time() - began }
			if not ok then
				tooling.eprint(`scripts/ci.luau: FAILED: {s.job}: {s.name}`)
				failed = true
			end
		end
		table.insert(results, r)
		if onResult then
			onResult(r)
		end
	end
	return results, not failed
end

-- The image tag ------------------------------------------------------------------------------------------------------

--- The paths a .dockerignore of the form `*` then `!path` lines admits.
function ci.contextPaths(dockerignore: string): { string }
	local paths = {}
	for _, line in tooling.lines(dockerignore) do
		local path = string.match(tooling.trim(line), "^!(.+)$")
		if path then
			table.insert(paths, (string.gsub(path, "/+$", "")))
		end
	end
	return paths
end

--- The CI image's tag: a hash of every file in its build context (path and content, as git stores it, so a checkout's
--- line endings do not change it), committed or not.
function ci.imageTag(root: string): string
	local ignore = tooling.read(`{root}/tooling/ci/Dockerfile.dockerignore`) or error("cannot read tooling/ci/Dockerfile.dockerignore")
	local listed = exec(concat({ "git", "ls-files", "--cached", "--others", "--exclude-standard", "--" }, ci.contextPaths(ignore)), { cwd = root })
	if not listed.ok then
		error(`git ls-files failed: {listed.stderr}`)
	end
	local files = {}
	for _, f in tooling.lines(listed.stdout) do
		if tooling.isFile(`{root}/{f}`) then
			table.insert(files, f)
		end
	end
	table.sort(files)
	local hashed = exec(concat({ "git", "hash-object", "--" }, files), { cwd = root })
	if not hashed.ok then
		error(`git hash-object failed: {hashed.stderr}`)
	end
	local blobs = tooling.lines(hashed.stdout)
	local manifest = {}
	for i, f in files do
		table.insert(manifest, `{blobs[i]} {f}`)
	end
	local folder = tooling.mktemp("neoc-ci-tag")
	tooling.writeFile(`{folder}/manifest`, table.concat(manifest, "\n") .. "\n")
	local digest = exec({ "git", "hash-object", "--no-filters", `{folder}/manifest` })
	tooling.rmrf(folder)
	return string.sub(tooling.trim(digest.stdout), 1, 16)
end

-- Receipts -----------------------------------------------------------------------------------------------------------

export type Receipt = {
	commit: string,
	dirty: boolean,
	host: string,
	image: boolean,
	selection: string,
	jobs: { string },
	steps: { Result },
	passed: boolean,
}

--- The receipts as the "Ran locally" section of a pull request description.
function ci.markdown(receipts: { Receipt }): string
	local lines = { "## Ran locally", "" }
	local ran: { [string]: boolean } = {}
	for _, r in receipts do
		local where = if r.image then `{r.host}, in the CI image` else `{r.host}, on the host`
		table.insert(lines, `Commit \`{string.sub(r.commit, 1, 12)}\`{if r.dirty then " (with uncommitted changes)" else ""}, {where}: {if r.passed then "**passed**" else "**failed**"}. Selection: {r.selection}.`)
		table.insert(lines, "")
		table.insert(lines, "| Job | Step | Result |")
		table.insert(lines, "| --- | --- | --- |")
		for _, s in r.steps do
			local result = if s.status == "pass" then `passed ({s.seconds or 0} s)`
				elseif s.status == "fail" then `**failed** ({s.seconds or 0} s)`
				else `{s.status}: {s.reason or ""}`
			table.insert(lines, `| {s.job} | {(string.gsub(s.step, "|", "\\|"))} | {result} |`)
		end
		table.insert(lines, "")
		for _, job in r.jobs do
			ran[`{job}@{r.host}`] = true
		end
	end
	table.insert(lines, "Not run here (why):")
	table.insert(lines, "")
	local none = true
	for _, lane in ci.LANES do
		local covered = false
		for key in ran do
			if tooling.startsWith(key, `{lane.job}@{lane.platform}`) then
				covered = true
			end
		end
		if not covered then
			table.insert(lines, `- \`{lane.name}\`: {lane.why}`)
			none = false
		end
	end
	if none then
		table.insert(lines, "- nothing")
	end
	return table.concat(lines, "\n")
end

-- Entry point --------------------------------------------------------------------------------------------------------

local function hostContext(root: string, options: { [string]: any }): Context
	local os_ = string.lower(system.os)
	local platform = if os_ == "windows_nt" then "windows" elseif os_ == "darwin" then "macos" else "linux"
	local arch = "x86_64"
	if platform ~= "windows" then
		local m = tooling.trim(exec({ "uname", "-m" }).stdout)
		arch = if m == "aarch64" or m == "arm64" then "aarch64" else "x86_64"
	end
	return {
		root = root,
		platform = platform,
		arch = arch,
		image = process.env.NEOC_CI_IMAGE == "1",
		clean = options.clean == true,
		prebuilt = options.prebuilt == true,
		runId = `{os.time()}{math.random(100, 999)}`,
		images = options.images,
		env = process.env :: any,
	}
end

-- The selection: CI's (NEOC_CI_SELECTION) unless a base or --full was asked for, else the selector's for this checkout.
local function selection(root: string, options: { [string]: any }): Selection
	local given = process.env.NEOC_CI_SELECTION
	if given and given ~= "" and options.base == nil and not options.full then
		return ci.fromOutputs(json.deserialize(given) :: any)
	end
	local metadata = exec({ "cargo", "metadata", "--format-version", "1", "--no-deps", "--offline" }, { cwd = root })
	if not metadata.ok then
		error(`cargo metadata failed:\n{metadata.stderr}`)
	end
	local ws = affected.workspace(json.deserialize(metadata.stdout) :: any)
	if options.full then
		return ci.fromOutputs(affected.select(ws, {}, "a full run (--full)"))
	end
	local base = options.base or "origin/main"
	local files = affected.gitFiles(base, "HEAD", true)
	if files == nil then
		return ci.fromOutputs(affected.select(ws, {}, `the base {base} is unknown`))
	end
	-- uncommitted changes count: a run before committing checks what is in the working tree
	local dirty = exec({ "git", "status", "--porcelain", "-z", "--untracked-files=all" }, { cwd = root })
	local seen: { [string]: boolean } = {}
	for _, f in files do
		seen[f] = true
	end
	for _, path in ci.statusPaths(dirty.stdout) do
		if not seen[path] then
			seen[path] = true
			table.insert(files, path)
		end
	end
	local out = affected.select(ws, files, nil)
	-- the changed files, even when a shared root selects everything: the changed .feature files still run first
	out.files = files
	return ci.fromOutputs(out)
end

--- The paths `git status --porcelain -z` names: each entry's path, and for a rename or copy its source too (a file moved
--- out of a crate changes that crate as much as the folder it moved to).
function ci.statusPaths(text: string): { string }
	local fields = tooling.split(text, "\0")
	local out = {}
	local i = 1
	while i <= #fields do
		local entry = fields[i]
		if #entry > 3 then
			local xy = string.sub(entry, 1, 2)
			table.insert(out, string.sub(entry, 4))
			if string.find(xy, "[RC]") and fields[i + 1] and fields[i + 1] ~= "" then
				i += 1
				table.insert(out, fields[i])
			end
		end
		i += 1
	end
	return out
end

local USAGE = "usage: scripts/ci.luau <job>|--affected|image-tag|--receipt-markdown [FILE...]|--list [--base REF] [--full] [--receipt FILE]"
	.. " [--clean-workspace-crates] [--prebuilt] [--image NAME]..."

function ci.main(): number
	-- `.\\scripts\\ci.luau` or `F:\\repo\\scripts\\ci.luau` from PowerShell names the same script
	local script = tooling.slashes(process.args[1])
	local root = tooling.realpath(`{string.match(script, "^(.*)/[^/]*$") or "."}/..`)
	local options: { [string]: any } = {}
	local positional: { string } = {}
	local i = 2
	while process.args[i] ~= nil do
		local arg = process.args[i]
		local function value(): string
			i += 1
			return process.args[i] or error(`{arg} needs a value\n{USAGE}`)
		end
		if arg == "--affected" then
			options.affected = true
		elseif arg == "--full" then
			options.full = true
		elseif arg == "--base" then
			options.base = value()
		elseif arg == "--receipt" then
			options.receipt = value()
		elseif arg == "--clean-workspace-crates" then
			options.clean = true
		elseif arg == "--prebuilt" then
			options.prebuilt = true
		elseif arg == "--image" then
			options.images = options.images or {}
			table.insert(options.images, value())
		elseif arg == "--receipt-markdown" then
			options.markdown = true
		elseif arg == "--list" then
			print(table.concat(ci.ORDER, "\n") .. "\nnative-arm64\nstamp")
			return 0
		elseif arg == "-h" or arg == "--help" then
			print(USAGE)
			return 0
		elseif string.sub(arg, 1, 1) == "-" then
			tooling.eprint(`unknown option {arg}\n{USAGE}`)
			return 2
		else
			table.insert(positional, arg)
		end
		i += 1
	end

	if positional[1] == "image-tag" then
		print(ci.imageTag(root))
		return 0
	end
	if options.markdown then
		local files = if #positional > 0 then positional else { `{root}/target/ci/receipt.json` }
		local receipts = {}
		for _, f in files do
			table.insert(receipts, json.deserialize(tooling.read(f) or error(`cannot read the receipt {f}`)) :: any)
		end
		print(ci.markdown(receipts))
		return 0
	end

	local jobs: { string }
	if options.affected then
		if #positional > 0 then
			tooling.eprint(`--affected runs the selected jobs: name no job\n{USAGE}`)
			return 2
		end
		jobs = ci.ORDER
	elseif #positional == 1 and ci.JOBS[positional[1]] then
		jobs = { positional[1] }
	else
		tooling.eprint(`name one job ({table.concat(ci.ORDER, ", ")}, native-arm64), or --affected\n{USAGE}`)
		return 2
	end

	local ctx = hostContext(root, options)
	for _, job in jobs do
		local why = ci.refusal(job, ctx)
		if why then
			tooling.eprint(why)
			return 2
		end
	end

	local sel = selection(root, options)
	print(`scripts/ci.luau: selection: {sel.reason}`)
	local steps: { Step } = {}
	for _, job in jobs do
		for _, s in ci.JOBS[job](sel, ctx) do
			table.insert(steps, s)
		end
	end

	local receiptPath = options.receipt
		or process.env.NEOC_CI_RECEIPT
		or (if options.affected then `{root}/target/ci/receipt.json` else `{root}/target/ci/receipt-{jobs[1]}.json`)
	local commit = tooling.trim(exec({ "git", "rev-parse", "HEAD" }, { cwd = root }).stdout)
	local dirty = tooling.trim(exec({ "git", "status", "--porcelain" }, { cwd = root }).stdout) ~= ""
	local host = if ctx.platform == "linux" and ctx.arch == "aarch64" then "linux-aarch64" else ctx.platform
	local done: { Result } = {}
	local function write(passed: boolean)
		local receipt = {
			commit = commit,
			dirty = dirty,
			host = host,
			image = ctx.image,
			selection = sel.reason,
			jobs = jobs,
			steps = done,
			passed = passed,
		}
		tooling.writeFile(receiptPath, json.serialize(receipt :: any, true))
	end
	write(false)
	local _, passed = ci.execute(steps, function(s)
		return ci.runStep(s, root)
	end, function(r)
		table.insert(done, r)
		write(false)
	end)
	write(passed)
	print(`\nscripts/ci.luau: {if passed then "passed" else "FAILED"}; receipt: {receiptPath}`)
	return if passed then 0 else 1
end

if tooling.isMain("ci.luau") then
	tooling.guard(ci.main)
end

return ci

-- Unit tests for scripts/affected.luau over a small fake workspace:
--   scripts/lute.sh run scripts/affected.test.luau
-- (the port of scripts/test_affected.py: every case kept)

local test = require("@std/test")
local runner = require("@std/test/runner")
local affected = require("./affected")

local ROOT = "/w"

type Dependency = { name: string, kind: string? }

local function package(name: string, directory: string, deps: { string }?, dev: { string }?, build: { string }?)
	local dependencies: { Dependency } = {}
	for _, d in deps or {} do
		table.insert(dependencies, { name = d })
	end
	for _, d in dev or {} do
		table.insert(dependencies, { name = d, kind = "dev" })
	end
	for _, d in build or {} do
		table.insert(dependencies, { name = d, kind = "build" })
	end
	table.insert(dependencies, { name = "serde" }) -- third party: never an edge
	return { name = name, manifest_path = `{ROOT}/{directory}/Cargo.toml`, dependencies = dependencies }
end

-- core <- json <- vm <- neoc ; core <- cloud-domain <- neocloud ; neoc has a dev dependency on kit-support
local METADATA = {
	workspace_root = ROOT,
	packages = {
		package("neoc-vm-core", "crates/neoc-vm-core"),
		package("neoc-vm-lib-json", "crates/neoc-vm-lib/json", { "neoc-vm-core" }),
		package("neoc-vm", "crates/neoc-vm", { "neoc-vm-lib-json", "neoc-vm-core" }),
		package("neoc-module", "crates/neoc-module"),
		package("neoc", "crates/neoc", { "neoc-vm" }, { "neoc-module" }),
		package("neoc-types", "tooling/neoc-types", { "neoc-vm" }),
		package("neocloud-domain", "crates/neocloud/crates/domain", { "neoc-vm-core" }),
		package("neocloud", "crates/neocloud", { "neocloud-domain" }, nil, { "neoc-abi" }),
		package("neoc-abi", "crates/neoc-abi"),
	},
}
local WS = affected.workspace(METADATA :: any)

local function run(...: string): { [string]: any }
	return affected.select(WS, { ... }, nil)
end

local function full(reason: string): { [string]: any }
	return affected.select(WS, {}, reason)
end

local function without(names: { string }, drop: { string }): { string }
	local out = {}
	for _, n in names do
		if not table.find(drop, n) then
			table.insert(out, n)
		end
	end
	return out
end

local function same(assert: any, actual: { string }, expected: { string }, message: string?)
	assert.eq(table.concat(actual, ","), table.concat(expected, ","), message)
end

local function has(list: { string }, value: string): boolean
	return table.find(list, value) ~= nil
end

test.suite("Selector", function(suite)
	suite:case("leaf library runs itself and its dependents only", function(assert)
		local r = run("crates/neoc-vm-lib/json/src/lib.rs")
		same(assert, r.packages, { "neoc", "neoc-types", "neoc-vm", "neoc-vm-lib-json" })
		assert.that(r.neoc and not r.neocloud and not r.full)
	end)

	suite:case("core fans out through every dependent", function(assert)
		local r = run("crates/neoc-vm-core/src/lib.rs")
		same(assert, r.packages, without(WS.names, { "neoc-module", "neoc-abi" }))
		assert.that(r.neoc and r.neocloud)
	end)

	suite:case("dev and build dependencies count", function(assert)
		assert.that(has(run("crates/neoc-module/src/lib.rs").packages, "neoc")) -- dev
		assert.that(has(run("crates/neoc-abi/build.rs").packages, "neocloud")) -- build
	end)

	suite:case("deepest package owns a nested file", function(assert)
		local r = run("crates/neocloud/crates/domain/src/lib.rs")
		same(assert, r.packages, { "neocloud", "neocloud-domain" })
		assert.that(not r.neoc)
	end)

	suite:case("a feature file selects its crate", function(assert)
		local r = run("crates/neoc-vm-lib/json/features/parse.feature")
		assert.eq(r.packages[1], "neoc") -- dependents too
		assert.that(has(r.packages, "neoc-vm-lib-json"))
	end)

	suite:case("documentation only", function(assert)
		local r = run(
			"README.md",
			"crates/neoc/requirements/designs/a.md",
			"_docs/x/neoc.md",
			".issues/README.md",
			".issues/mlua/a.md"
		)
		assert.that(r.docs_only and not r.rust and not r.images and not r.spec_neoc and not r.full)
	end)

	suite:case("a change to the log of Lute's bugs runs neoc's features", function(assert)
		-- feature files cite `.issues/lute/<file>.md`, and the features suite (neoc's test target) checks the file is there
		for _, path in { ".issues/lute/a-bug.md", ".issues/lute/new-bug.md" } do
			local r = run(path)
			assert.that(has(r.packages, "neoc"), path)
			assert.that(r.rust and not r.docs_only and not r.full, path)
		end
	end)

	suite:case("a readme in a crate selects no rust", function(assert)
		assert.that(not run("crates/neoc-vm-lib/json/README.md").rust)
	end)

	suite:case("a template inside a crate is an input of it", function(assert)
		local r = run("crates/neoc/templates/app/README.md")
		assert.that(not r.docs_only)
		same(assert, r.packages, { "neoc" })
	end)

	suite:case("a story runs the matching spec and the bench inventory", function(assert)
		local r = run("crates/neocloud/requirements/stories/001-x.md")
		assert.that(r.spec_neocloud and r.bench and not r.spec_neoc and not r.docs_only)
		assert.that(run("crates/neoc/requirements/index.md").spec_neoc)
	end)

	suite:case("anything under examples runs both specs", function(assert)
		for _, path in {
			"examples/text_utils/a.luau",
			"examples/hash-tool/rust/src/lib.rs",
			"examples/greeter-app/README.md",
		} do
			local r = run(path)
			assert.that(r.spec_neoc and r.spec_neocloud, path)
		end
	end)

	suite:case("a feature file of the CLI also runs the strict type check of feature scripts", function(assert)
		local r = run("crates/neoc/features/001-run-a-script.feature")
		assert.that(table.find(r.packages, "neoc") ~= nil)
		assert.that(table.find(r.packages, "neoc-types") ~= nil)
	end)

	suite:case("an example's script runs the strict type check", function(assert)
		local r = run("examples/fast_hash/example.luau")
		assert.that(table.find(r.packages, "neoc-types") ~= nil)
	end)

	suite:case("a source file of the CLI does not run the strict type check", function(assert)
		local r = run("crates/neoc/src/main.rs")
		assert.that(table.find(r.packages, "neoc-types") == nil)
	end)

	suite:case("native fixture runs both specs", function(assert)
		local r = run("crates/neoc-module/tests/fixture/src/lib.rs")
		assert.that(r.spec_neoc and r.spec_neocloud)
	end)

	suite:case("example readme is test input", function(assert)
		local r = run("examples/greeter-app/README.md")
		assert.that(not r.docs_only)
		assert.that(r.spec_neoc)
	end)

	suite:case("console only selects neocloud and not neoc", function(assert)
		local r = run("crates/neocloud/console/src/App.svelte")
		assert.that(r.console and r.neocloud and r.spec_neocloud)
		assert.that(not (r.neoc or r.spec_neoc or r.full))
	end)

	suite:case("dockerfile selects images and spec but no rust", function(assert)
		local r = run("Dockerfile")
		assert.that(r.images and r.spec_neoc and not r.rust)
		r = run("crates/neocloud/Dockerfile")
		assert.that(r.images and r.spec_neocloud and not r.spec_neoc and not r.rust)
	end)

	suite:case("benchmarks only", function(assert)
		local r = run("crates/neocloud/benchmarks/openresty/run.sh")
		assert.that(r.bench and not r.rust and not r.images)
	end)

	suite:case("spec harness serves both suites and a suite only its own", function(assert)
		assert.that(run("spec/harness/runner.py").spec_neoc and run("spec/harness/runner.py").spec_neocloud)
		local r = run("spec/neoc/test_020_run_an_inline_snippet.py")
		assert.that(r.spec_neoc and not r.spec_neocloud and not r.rust)
	end)

	suite:case("module kit", function(assert)
		local r = run("tooling/module-kit/neoc-kit")
		assert.that(r.kit and r.images and not r.rust)
		assert.that(run("crates/neoc-module/src/lib.rs").kit)
	end)

	suite:case("shared roots run everything", function(assert)
		for _, path in {
			"Cargo.lock",
			"Cargo.toml",
			"rust-toolchain.toml",
			"deny.toml",
			".cargo/config.toml",
			".github/workflows/ci.yml",
			".github/actions/affected/action.yml",
			"scripts/affected.luau",
			"scripts/ci.luau",
			"scripts/ci.test.luau",
			"tooling/ci/Dockerfile",
			"tooling/ci/run.sh",
			"scripts/lute.sh",
			"spec/requirements.txt",
		} do
			local r = run("README.md", path)
			assert.that(r.full, path)
			same(assert, r.packages, WS.names)
		end
	end)

	suite:case("the pull request template is documentation", function(assert)
		local r = run(".github/pull_request_template.md")
		assert.that(r.docs_only and not r.full and not r.rust)
	end)

	suite:case("unclassified path runs everything", function(assert)
		assert.that(run("mystery/file.bin").full)
	end)

	suite:case("manifest change selects deny", function(assert)
		assert.that(run("crates/neoc-vm-core/Cargo.toml").deps)
		assert.that(not run("crates/neoc-vm-core/src/lib.rs").deps)
	end)

	suite:case("forced full and empty diff", function(assert)
		assert.that(full("nightly").full)
		local r = run()
		assert.that(not (r.full or r.rust or r.docs_only))
	end)

	suite:case("windows list leaves out neocloud", function(assert)
		local r = run("crates/neoc-vm-core/src/lib.rs")
		assert.that(not has(r.packages_no_neocloud, "neocloud"))
		assert.that(has(r.packages_no_neocloud, "neoc"))
	end)

	suite:case("cargo args", function(assert)
		local r = run("crates/neoc-vm-lib/json/src/lib.rs")
		assert.eq(r.cargo_args, "-p neoc -p neoc-types -p neoc-vm -p neoc-vm-lib-json")
		r = run("crates/neoc-vm-core/src/lib.rs")
		assert.strContains(r.cargo_args, "-p neocloud-domain")
		assert.strNotContains(r.cargo_args_no_neocloud, "neocloud")
		assert.eq(run("crates/neocloud/crates/domain/src/lib.rs").cargo_args_no_neocloud, "") -- nothing, never bare cargo
		assert.eq(run("README.md").cargo_args, "")
		local everything = full("x")
		assert.eq(everything.cargo_args, "--workspace")
		assert.eq(everything.cargo_args_no_neocloud, "--workspace --exclude neocloud --exclude neocloud-domain")
	end)

	suite:case("the lute scoreboard runs when neoc or its own files change", function(assert)
		for _, path in {
			"crates/neoc-vm-core/src/luau_require.rs",
			"crates/neoc-vm-lib/json/src/lib.rs",
			"crates/neoc/src/main.rs",
		} do
			assert.that(run(path).lute, path)
		end
		for _, path in {
			"scripts/lute-tests.luau",
			"scripts/lute-tests.check.luau",
			"scripts/lute-tests.floor",
			"scripts/lute-paired.luau",
			"scripts/lute-paired.test.luau",
			"scripts/lute-paired.baseline.txt",
			"scripts/lute-surface.probe.luau",
			"scripts/lute-surface.variances.json",
			"scripts/lute-tests.fixtures/tests/std/pass.test.luau",
			"scripts/lute.ps1", -- (scripts/lute.sh builds the CI image: a shared root)
		} do
			local r = run(path)
			assert.that(r.lute and not r.full, path)
			same(assert, r.packages, { "neoc" }, path) -- the job that runs it builds the binary
		end
		assert.that(not run("crates/neocloud/crates/domain/src/lib.rs").lute)
		assert.that(not run("README.md").lute)
		assert.that(full("nightly").lute)
	end)

	suite:case("inert script runs nothing", function(assert)
		for _, path in {
			"scripts/install.sh",
			"scripts/install.check.luau",
			"scripts/stamp-version.luau",
			"scripts/stamp-version.test.luau",
			"scripts/lute-coverage.luau",
			"scripts/lute-coverage.check.luau",
			"scripts/lute.check.sh",
			"scripts/lockfiles.luau",
			"scripts/lockfiles.test.luau",
			"scripts/features/lockfiles.feature",
			"scripts/features/steps/lockfiles_steps.luau",
			"tooling/packaging-poc/demo.sh",
			"tooling/packaging-poc/tools/neoc_poc.py",
		} do
			local r = run(path)
			assert.that(not (r.rust or r.full or r.images or r.lute), path)
		end
	end)

	suite:case("the selector's own spec is still full", function(assert)
		for _, path in {
			"scripts/features/affected.feature",
			"scripts/features/steps/affected_steps.luau",
			"scripts/gherkin.luau",
		} do
			assert.that(run(path).full, path)
		end
	end)

	suite:case("unknown base is full", function(assert)
		assert.eq(affected.gitFiles(string.rep("0", 40), "HEAD", false), nil)
		assert.eq(affected.gitFiles(string.rep("deadbeef", 5), "HEAD", false), nil)
	end)

	suite:case("github output lines", function(assert)
		local lines = affected.asGithub(run("crates/neoc-vm-core/src/lib.rs"))
		assert.that(has(lines, "full=false"))
		local found = false
		for _, line in lines do
			if string.sub(line, 1, #"packages=neoc ") == "packages=neoc " then
				found = true
			end
		end
		assert.that(found)
	end)
end)

runner.runRegisteredTests()

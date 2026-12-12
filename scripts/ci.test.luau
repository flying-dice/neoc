-- Unit tests for scripts/ci.luau: which steps each job plans for a selection and a host, how a run stops, retries and
-- records, the image tag's context and the receipt's Markdown. Nothing here runs a job:
--   scripts/lute.sh run scripts/ci.test.luau

local test = require("@std/test")
local runner = require("@std/test/runner")
local ci = require("./ci")

local function selection(over: { [string]: any }?): ci.Selection
	local base: { [string]: any } = {
		full = false,
		reason = "selected by dependency and path",
		rust = true,
		cargo_args = "-p neoc -p neoc-vm",
		cargo_args_no_neocloud = "-p neoc -p neoc-vm",
		neoc = true,
		neocloud = false,
		console = false,
		kit = false,
		images = false,
		spec_neoc = false,
		spec_neocloud = false,
		deps = false,
		lute = false,
	}
	for k, v in over or {} do
		base[k] = v
	end
	return base :: any
end

local function context(platform: string, image: boolean?, over: { [string]: any }?): ci.Context
	local ctx: { [string]: any } = {
		root = ".",
		platform = platform,
		arch = "x86_64",
		image = if image == nil then platform == "linux" else image,
		clean = false,
		prebuilt = false,
		env = { HOME = "/home/ci" },
	}
	for k, v in over or {} do
		ctx[k] = v
	end
	return ctx :: any
end

local function find(steps: { ci.Step }, name: string): ci.Step
	for _, s in steps do
		if s.name == name then
			return s
		end
	end
	error(`no step named {name}`)
end

local function has(list: { string }, value: string): boolean
	for _, v in list do
		if v == value then
			return true
		end
	end
	return false
end

test.suite("selection", function(suite)
	suite:case("the changes job's outputs (strings) become booleans; the selector's booleans pass through", function(check)
		local fromGithub = ci.fromOutputs({ full = "true", neoc = "false", lute = "true", cargo_args = "--workspace", reason = "a tag" })
		check.eq(fromGithub.full, true)
		check.eq(fromGithub.neoc, false)
		check.eq(fromGithub.lute, true)
		check.eq(fromGithub.images, false)
		check.eq(fromGithub.cargo_args, "--workspace")
		check.eq(fromGithub.cargo_args_no_neocloud, "")
		local fromSelector = ci.fromOutputs({ neocloud = true, files = { "a.feature" } })
		check.eq(fromSelector.neocloud, true)
		check.eq((fromSelector.files :: { string })[1], "a.feature")
	end)
	suite:case("a package list splits into words, and an empty one into none", function(check)
		check.eq(#ci.words("-p a -p b"), 4)
		check.eq(#ci.words(""), 0)
		check.eq(#ci.words("--workspace --exclude neocloud"), 3)
	end)
end)

test.suite("lint", function(suite)
	suite:case("with no Rust affected, rustfmt and clippy are skipped with the reason and the scripts still run", function(check)
		local steps = ci.lint(selection({ rust = false, cargo_args = "" }), context("linux"))
		check.eq(find(steps, "cargo fmt --check").skip, "no Rust package is affected")
		check.eq(find(steps, "cargo clippy --all-targets").skip, "no Rust package is affected")
		check.eq(find(steps, "the CI script's tests").skip, nil)
		check.eq(has(find(steps, "the CI script's tests").argv :: { string }, "scripts/ci.test.luau"), true)
	end)
	suite:case("fmt runs first and clippy last, over the affected packages, with warnings denied", function(check)
		local steps = ci.lint(selection(), context("linux"))
		check.eq(steps[1].name, "cargo fmt --check")
		local clippy = steps[#steps]
		check.eq(clippy.name, "cargo clippy --all-targets")
		check.eq(table.concat(clippy.argv :: { string }, " "), "cargo clippy --all-targets -p neoc -p neoc-vm")
		check.eq((clippy.env :: any).RUSTFLAGS, "-D warnings")
	end)
	suite:case("a cleaned cache drops the workspace crates before clippy, only when asked", function(check)
		local plain = ci.lint(selection(), context("linux"))
		local cleaned = ci.lint(selection(), context("linux", true, { clean = true }))
		check.eq(#cleaned, #plain + 1)
		check.eq(cleaned[#cleaned - 1].name, "clean workspace crates")
	end)
end)

test.suite("deny and workflow-lint", function(suite)
	suite:case("cargo-deny runs only when a manifest or lock file changed, and its download is retried", function(check)
		local idle = ci.deny(selection(), context("linux"))
		check.eq(idle[1].skip, "no manifest, lock file or deny.toml changed")
		local busy = ci.deny(selection({ deps = true }), context("linux"))
		check.eq(busy[1].skip, nil)
		check.eq(busy[1].attempts, 3)
		check.eq(table.concat(busy[2].argv :: { string }, " "), "cargo-deny --offline check")
	end)
	suite:case("actionlint runs when a workflow changed or on a full run", function(check)
		check.eq(ci.workflowLint(selection({ files = { "crates/neoc/src/main.rs" } }), context("linux"))[1].skip, "no workflow changed")
		check.eq(ci.workflowLint(selection({ files = { ".github/workflows/ci.yml" } }), context("linux"))[1].skip, nil)
		check.eq(ci.workflowLint(selection({ full = true }), context("linux"))[1].skip, nil)
	end)
end)

test.suite("test", function(suite)
	suite:case("Linux in the image: every feature runs and a missing luau-lsp fails the strict checks", function(check)
		local steps = ci.test(selection({ lute = true }), context("linux"))
		local cargo = find(steps, "cargo test (affected packages)")
		check.eq((cargo.env :: any).CUCUMBER_FILTER_TAGS, nil)
		check.eq((cargo.env :: any).NEOC_REQUIRE_LUAU_LSP, "1")
		check.eq((cargo.env :: any).NEOC_FEATURES_SELFCHECK, "1")
		check.eq(find(steps, "Lute scoreboard (story 030)").skip, nil)
		check.eq(find(steps, "Lute and neoc paired suites (story 037)").skip, nil)
		check.eq(find(steps, "package installs recover after filesystem faults (story 040)").skip, nil)
		-- the image has the toolchain: no rustup step
		check.eq(steps[1].name, "cargo fetch")
	end)
	suite:case("Windows: no NeoCloud crates, the Docker, Lute and luau-lsp features left out, the Windows paired gate", function(check)
		local sel = selection({ lute = true, neocloud = true, cargo_args = "-p neoc -p neocloud", cargo_args_no_neocloud = "-p neoc" })
		local steps = ci.test(sel, context("windows"))
		check.eq(steps[1].name, "the pinned toolchain")
		check.eq(table.concat(find(steps, "cargo build").argv :: { string }, " "), "cargo build -p neoc")
		local cargo = find(steps, "cargo test (affected packages)")
		check.eq((cargo.env :: any).CUCUMBER_FILTER_TAGS, "not @needs-docker and not @needs-lute and not @needs-luau-lsp")
		check.eq((cargo.env :: any).NEOC_REQUIRE_LUAU_LSP, nil)
		check.eq(find(steps, "the pinned Lute and its cache").skip, "Linux and macOS only")
		check.eq(find(steps, "Lute and neoc paired suites (story 037, Windows)").skip, nil)
		check.eq(find(steps, "an embedded node runs the local package and app workflows").skip, "Linux only")
		check.eq(find(steps, "Lute scoreboard (story 030)").skip, "Linux only")
	end)
	suite:case("macOS: Docker and luau-lsp features left out; the Lute launcher's cache is checked", function(check)
		local steps = ci.test(selection({ lute = true }), context("macos"))
		check.eq((find(steps, "cargo test (affected packages)").env :: any).CUCUMBER_FILTER_TAGS, "not @needs-docker and not @needs-luau-lsp")
		check.eq(find(steps, "the pinned Lute and its cache").skip, nil)
	end)
	suite:case("nothing affected: every step is skipped, none runs cargo bare", function(check)
		local steps = ci.test(selection({ rust = false, cargo_args = "", cargo_args_no_neocloud = "", neoc = false }), context("linux"))
		for _, s in steps do
			check.eq(s.skip, "no Rust package is affected")
		end
	end)
	suite:case("the walkthroughs run only for what they exercise", function(check)
		local steps = ci.test(selection({ neoc = false, neocloud = true }), context("linux"))
		check.eq(find(steps, "the reference NeoCloud module builds and is granted").skip, nil)
		check.eq(find(steps, "the reference neoc module builds and is granted").skip, "neoc is not affected")
	end)
end)

test.suite("changed features", function(suite)
	suite:case("each changed .feature file is routed to its suite, or says where it already ran", function(check)
		check.eq(ci.featureSuite("crates/neocloud/features/041-install-by-name.feature"), "karate")
		check.eq(ci.featureSuite("crates/neocloud/console/features/037-x.feature"), "karate")
		local _, why = ci.featureSuite("crates/neoc-vm-lute-native/fs/features/read.feature")
		check.eq(why, "ran in test (neoc's cucumber suite)")
		_, why = ci.featureSuite("scripts/features/affected.feature")
		check.eq(why, "ran in lint (scripts/gherkin.luau)")
		_, why = ci.featureSuite("crates/neocloud/features/support/x.feature")
		check.eq(why, "runs with the suite or patch it supports")
		local suiteName, none = ci.featureSuite("crates/neoc/src/main.rs")
		check.eq(suiteName, nil)
		check.eq(none, nil)
	end)
	suite:case("the changed Karate features run first, together; a full run leaves them to the full suites", function(check)
		local files = { "scripts/features/affected.feature", "crates/neocloud/features/041-install-by-name.feature", "crates/neocloud/features/043-develop-and-publish-an-app.feature" }
		local steps = ci.changedFeatures(selection({ files = files }), context("linux"))
		check.eq(steps[1].name, "Karate: crates/neocloud/features/041-install-by-name.feature crates/neocloud/features/043-develop-and-publish-an-app.feature")
		check.eq(steps[2].skip, "ran in lint (scripts/gherkin.luau)")
		check.eq(ci.changedFeatures(selection({ full = true }), context("linux"))[1].skip, "the changed files are not known (no diff base): every suite runs in full later")
		-- a shared root selects everything, and the changed Karate feature still runs first
		local fullWithFiles = ci.changedFeatures(selection({ full = true, files = { ".github/workflows/ci.yml", "crates/neocloud/features/041-install-by-name.feature" } }), context("linux"))
		check.eq(fullWithFiles[1].name, "Karate: crates/neocloud/features/041-install-by-name.feature")
		check.eq(ci.changedFeatures(selection({ files = { "README.md" } }), context("linux"))[1].skip, "no .feature file changed")
	end)
end)

test.suite("images, spec and features", function(suite)
	suite:case("the images are built for this host's architecture, each followed by its smoke test", function(check)
		local steps = ci.imagesJob(selection({ images = true }), context("linux"))
		local names = {}
		for _, s in steps do
			table.insert(names, s.name)
		end
		check.eq(table.concat(names, "; "), "build neoc (amd64); smoke test neoc; native modules load into the stripped binary (native-test); "
			.. "build neocloud (amd64); smoke test neocloud (the quick start); build neoc-module-kit (amd64); smoke test neoc-module-kit; "
			.. "remove this run's image tags")
		local arm = ci.imagesJob(selection({ images = true }), context("linux", false, { arch = "aarch64", images = { "neoc" } }))
		check.eq(arm[1].name, "build neoc (arm64)")
		check.eq(ci.imagesJob(selection(), context("linux"))[1].skip, "no image is affected")
	end)
	suite:case("a tag stamps its version and refreshes the lockfiles; anything else stamps nothing", function(check)
		local steps = ci.stamp(selection(), context("linux", true, { env = { RELEASE_TAG = "v1.2.3" } }))
		check.eq(steps[1].name, "stamp version v1.2.3")
		check.eq(steps[2].name, "refresh path-dependency lockfiles after the stamp")
		check.eq(ci.stamp(selection(), context("linux"))[1].skip, "not a release tag (RELEASE_TAG is empty)")
	end)
	suite:case("a local run tags its images for itself, so two runs on one engine never retag each other's", function(check)
		local mine = context("linux", true, { runId = "42" })
		check.eq(ci.localTag(mine, "neoc:spec-ci"), "neoc:spec-ci-42")
		check.eq(ci.localTag(context("linux", true, { runId = "42", prebuilt = true }), "neoc:spec-ci"), "neoc:spec-ci")
		local spec = ci.spec(selection({ spec_neoc = true }), mine)
		check.eq((find(spec, "spec/neoc (docker target)") :: any).skip, nil)
		check.eq(find(spec, "remove this run's image tags").always, true)
		check.eq(find(spec, "remove this run's image tags").skip, nil)
	end)
	suite:case("an image is built into the local Docker, unless the workflow built it", function(check)
		check.eq(table.concat(ci.buildArgv({ dockerfile = "Dockerfile", tag = "neoc:smoke", buildArgs = { "REVISION=abc" } }), " "),
			"docker buildx build -f Dockerfile --load -t neoc:smoke --build-arg REVISION=abc .")
		check.eq(table.concat(ci.buildArgv({ dockerfile = "Dockerfile", target = "native-test" }), " "), "docker buildx build -f Dockerfile --target native-test .")
		check.eq(table.concat(ci.buildArgv({ dockerfile = "Dockerfile", platform = "linux/amd64" }), " "), "docker buildx build -f Dockerfile --platform linux/amd64 .")
		local prebuilt = ci.imagesJob(selection({ images = true }), context("linux", true, { prebuilt = true, images = { "neoc" } }))
		check.eq(prebuilt[1].skip, "built by the workflow (with GitHub's layer cache)")
		check.eq(prebuilt[2].skip, nil)
		check.eq(ci.spec(selection({ spec_neoc = true }), context("linux", true, { prebuilt = true }))[1].skip, "built by the workflow (with GitHub's layer cache)")
	end)
	suite:case("the spec builds the neocloud image and runs its suites only when the NeoCloud spec is selected", function(check)
		local steps = ci.spec(selection({ spec_neoc = true }), context("linux"))
		check.eq(find(steps, "build neoc:spec-ci").skip, nil)
		check.eq(find(steps, "build neocloud:spec-ci").skip, "the NeoCloud spec is not affected")
		check.eq(find(steps, "spec/neocloud (docker target)").skip, "the neocloud spec is not affected")
		check.eq(find(steps, "nothing is left behind").always, true)
		check.eq(ci.spec(selection(), context("linux"))[1].skip, "neither executable spec is affected")
	end)
	suite:case("Karate runs on the image when an image is affected, else on the debug binary", function(check)
		local onImage = ci.features(selection({ images = true }), context("linux"))
		check.eq(onImage[2].name, "build neocloud:features-ci")
		check.eq((find(onImage, "the features (API and console)").env :: any).NEOCLOUD_IMAGE, "neocloud:features-ci")
		check.eq((find(onImage, "the features (API and console)").env :: any).NEOCLOUD_POSTGRES_DIR, nil)
		local seeded = ci.features(selection({ images = true }), context("linux", true, { env = { NEOCLOUD_POSTGRES_DIR = "/nonexistent/pg" } }))
		check.eq((find(seeded, "the features (API and console)").env :: any).NEOCLOUD_POSTGRES_DIR, "/tmp/neoc-ci-postgres-server-")
		check.eq(ci.postgresCopy("/x", { "19.0.0", "18.1.0" }), "/tmp/neoc-ci-postgres-server-18.1.0-19.0.0")
		check.eq(find(seeded, "the image's Postgres server, for the nodes").skip, nil)
		local onBinary = ci.features(selection({ console = true }), context("linux", true, { root = "/w" }))
		check.eq(onBinary[2].name, "build neocloud with its console")
		check.eq((find(onBinary, "the features (API and console)").env :: any).NEOCLOUD_BIN, "/w/target/debug/neocloud")
		check.eq(find(onBinary, "nothing is left behind").skip, "the binary's nodes are processes")
	end)
end)

test.suite("hosts", function(suite)
	suite:case("a Linux job refuses under Git Bash (Windows), naming WSL and the CI image; test runs anywhere", function(check)
		local why = ci.refusal("lint", context("windows")) :: string
		check.eq(string.find(why, "WSL", 1, true) ~= nil, true)
		check.eq(string.find(why, "CI image", 1, true) ~= nil, true)
		check.eq(ci.refusal("test", context("windows")), nil)
		check.eq(ci.refusal("test", context("macos")), nil)
	end)
	suite:case("on a Linux host outside the image, only the host lanes run", function(check)
		check.eq(ci.refusal("native-arm64", context("linux", false)), nil)
		check.eq(ci.refusal("images", context("linux", false)), nil)
		check.eq(string.find(ci.refusal("spec", context("linux", false)) :: string, "tooling/ci/run.sh", 1, true) ~= nil, true)
		check.eq(ci.refusal("spec", context("linux", true)), nil)
	end)
	suite:case("the launcher is lute.sh on Unix and lute.ps1 on Windows", function(check)
		check.eq(table.concat(ci.lute(context("linux"), "run", "x.luau"), " "), "sh scripts/lute.sh run x.luau")
		check.eq(ci.lute(context("windows"), "run", "x.luau")[6], "scripts/lute.ps1")
	end)
end)

test.suite("execution", function(suite)
	local function plan(): { ci.Step }
		return {
			{ job = "j", name = "skipped", skip = "not selected" },
			{ job = "j", name = "first" },
			{ job = "j", name = "breaks" },
			{ job = "j", name = "after" },
			{ job = "j", name = "cleanup", always = true },
		} :: any
	end
	suite:case("a run stops at the first failure; later steps are recorded as not run, an `always` step still runs", function(check)
		local ran = {}
		local results, passed = ci.execute(plan(), function(s)
			table.insert(ran, s.name)
			return s.name ~= "breaks"
		end)
		check.eq(passed, false)
		check.eq(table.concat(ran, ","), "first,breaks,cleanup")
		check.eq(results[1].status, "skipped")
		check.eq(results[1].reason, "not selected")
		check.eq(results[2].status, "pass")
		check.eq(results[3].status, "fail")
		check.eq(results[4].status, "not run")
		check.eq(results[4].reason, "an earlier step failed")
		check.eq(results[5].status, "pass")
	end)
	suite:case("every result is reported as it happens, so a receipt survives a crash", function(check)
		local seen = 0
		ci.execute(plan(), function()
			return true
		end, function()
			seen += 1
		end)
		check.eq(seen, 5)
	end)
	suite:case("a download is retried, with a pause between attempts, and gives up after the last", function(check)
		local calls, pauses = 0, 0
		local flaky: ci.Step = {
			job = "j",
			name = "fetch",
			attempts = 3,
			fn = function()
				calls += 1
				return calls == 3
			end,
		}
		check.eq(ci.runStep(flaky, ".", function()
			pauses += 1
		end), true)
		check.eq(calls, 3)
		check.eq(pauses, 2)
		local broken: ci.Step = { job = "j", name = "never", attempts = 2, fn = function()
			return false
		end }
		check.eq(ci.runStep(broken, ".", function() end), false)
		local raising: ci.Step = { job = "j", name = "raises", fn = function(): boolean
			error("boom")
		end }
		check.eq(ci.runStep(raising, ".", function() end), false)
	end)
end)

test.suite("local selection", function(suite)
	suite:case("uncommitted changes count, a rename or copy by both its paths", function(check)
		local text = "M  crates/a/src/lib.rs\0R  _docs/x.md\0crates/b/fixture.md\0?? new file.txt\0C  c2.rs\0c1.rs\0"
		check.eq(table.concat(ci.statusPaths(text), "|"), "crates/a/src/lib.rs|_docs/x.md|crates/b/fixture.md|new file.txt|c2.rs|c1.rs")
		check.eq(#ci.statusPaths(""), 0)
	end)
end)

test.suite("image tag and receipts", function(suite)
	suite:case("the build context is the `!` lines of the Dockerfile's .dockerignore", function(check)
		local paths = ci.contextPaths("# comment\n*\n!tooling/ci/\n!rust-toolchain.toml\n  !scripts/lute.sh  \n")
		check.eq(table.concat(paths, " "), "tooling/ci rust-toolchain.toml scripts/lute.sh")
	end)
	suite:case("the Markdown names the commit, every step's result and the lanes this host could not run", function(check)
		local linux: ci.Receipt = {
			commit = "0123456789abcdef",
			dirty = false,
			host = "linux",
			image = true,
			selection = "a manual run (full)",
			jobs = { "lint", "test" },
			passed = true,
			steps = {
				{ job = "lint", step = "cargo fmt --check", status = "pass", seconds = 3 },
				{ job = "test", step = "a | b", status = "skipped", reason = "not selected" },
			},
		}
		local text = ci.markdown({ linux })
		check.eq(string.find(text, "## Ran locally", 1, true) ~= nil, true)
		check.eq(string.find(text, "`0123456789ab`", 1, true) ~= nil, true)
		check.eq(string.find(text, "| lint | cargo fmt --check | passed (3 s) |", 1, true) ~= nil, true)
		check.eq(string.find(text, "| test | a \\| b | skipped: not selected |", 1, true) ~= nil, true)
		check.eq(string.find(text, "`test (windows-latest)`", 1, true) ~= nil, true)
		local windows: ci.Receipt = { commit = "0123456789abcdef", dirty = true, host = "windows", image = false, selection = "x", jobs = { "test" }, passed = true, steps = {} }
		local both = ci.markdown({ linux, windows })
		check.eq(string.find(both, "`test (windows-latest)`", 1, true), nil)
		check.eq(string.find(both, "`test (macos-latest)`", 1, true) ~= nil, true)
		check.eq(string.find(both, "(with uncommitted changes)", 1, true) ~= nil, true)
	end)
end)

runner.runRegisteredTests()

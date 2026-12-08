-- Checks scripts/stamp-version.luau on a disposable copy of the workspace Cargo.toml: it runs only on a release tag, so
-- a regression would first show on a release.
--   scripts/lute.sh run scripts/stamp-version.test.luau

local process = require("@lute/process")
local test = require("@std/test")
local runner = require("@std/test/runner")
local tooling = require("./tooling")

local SOURCE = tooling.realpath(string.match(process.args[1], "^(.*)/[^/]*$") or ".")

local MANIFEST = '[workspace]\nmembers = ["a"]\n\n[workspace.package]\nversion = "0.3.0"\nedition = "2021"\n\n[workspace.dependencies]\nx = { version = "1.0.0" }\nversion = "9.9.9"\n'

--- Runs the script from a fresh workspace copy; returns the result and the manifest afterwards.
local function stamp(tag: string): (tooling.Result, string)
	local root = tooling.mktemp("w57-stamp-")
	tooling.writeFile(`{root}/Cargo.toml`, MANIFEST)
	tooling.writeFile(`{root}/scripts/tooling.luau`, tooling.read(`{SOURCE}/tooling.luau`) :: string)
	tooling.writeFile(`{root}/scripts/stamp-version.luau`, tooling.read(`{SOURCE}/stamp-version.luau`) :: string)
	local run = tooling.run({ process.execPath(), "run", `{root}/scripts/stamp-version.luau`, tag })
	local after = tooling.read(`{root}/Cargo.toml`) :: string
	tooling.rmrf(root)
	return run, after
end

test.suite("stamp-version", function(suite)
	suite:case("a release tag stamps the first version line and prints the bare version", function(assert)
		local run, after = stamp("v1.2.3")
		assert.eq(run.exitcode, 0, run.stderr)
		assert.eq(tooling.trim(run.stdout), "1.2.3")
		assert.eq(after, (string.gsub(MANIFEST, 'version = "0.3.0"', 'version = "1.2.3"', 1)))
	end)

	suite:case("a pre-release tag keeps its suffix", function(assert)
		local run, after = stamp("v0.4.0-rc.1")
		assert.eq(run.exitcode, 0, run.stderr)
		assert.eq(tooling.trim(run.stdout), "0.4.0-rc.1")
		assert.that(tooling.contains(after, 'version = "0.4.0-rc.1"\nedition'), after)
	end)

	for _, bad in { "1.2.3", "v01.2.3", "v1.2", "v1.2.3-", "" } do
		suite:case(`'{bad}' is refused, exit 1, manifest untouched`, function(assert)
			local run, after = stamp(bad)
			assert.eq(run.exitcode, 1)
			assert.eq(run.stdout, "")
			assert.that(tooling.contains(run.stderr, "is not a release tag"), run.stderr)
			assert.eq(after, MANIFEST)
		end)
	end
end)

runner.runRegisteredTests()

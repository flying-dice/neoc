--!nocheck
-- Story 041: The CLI and API use the same install-by-name path.

local helpers = require("./helpers")
local target = require("../harness/target")

local STORY = { "neocloud", "041" }
local RELEASE = "v1.0.0"

local function released_app(t)
	local node, host = t.source_node(), t.hosts()
	local app = node:unique("install")
	host:publish(RELEASE, { ["install-1.0.0.tar.gz"] = helpers.app_archive(RELEASE) })
	local source = node:put(`/api/apps/{app}/source`, {
		kind = "github",
		url = host.gh_origin,
		token = host.GH_TOKEN,
		location = "acme/apps",
		asset = "install-*.tar.gz",
		auto_deploy = false,
	})
	assert(source.status == 200, source.text)
	assert(source.data.live == nil, "the release deployed before it was installed")
	return node, app
end

local function assert_released_app(spec, node, app)
	local source = helpers.view(node, app)
	if source.live == nil then
		local release = helpers.release_of(source, RELEASE)
		spec.ok(release ~= nil and release.status == "needs-approval", source)
		local accepted = node:post(`/api/apps/{app}/source/releases/{RELEASE}/accept`)
		spec.eq(accepted.status, 201, accepted.text)
	end
	local served = node:wait_app(app, function(response)
		return response.status == 200
	end)
	spec.eq(served.text, RELEASE)
end

return function(spec)
	spec.test("the API installs a configured app release by name", { story = STORY, ac = 2 }, function(t)
		local node, app = released_app(t)
		local installed = node:post("/api/installs", { name = app })
		spec.ok(installed.status >= 200 and installed.status < 300, installed.text)
		assert_released_app(spec, node, app)
	end)

	spec.test("the CLI installs a configured app release by name", { story = STORY, ac = 2 }, function(t)
		if target.isDocker() then
			t:skip("the CLI connects to the fixture node in the local target")
		end
		local node, app = released_app(t)
		local installed = node:cli({ "install", app })
		spec.eq(installed.code, 0, installed.stderr)
		assert_released_app(spec, node, app)
	end)
end

--!nocheck
-- Story 041: The CLI and API use the same install-by-name path.

local helpers = require("./helpers")
local nativeFixture = require("../harness/native")
local proc = require("../harness/proc")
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

-- Both clients send the same sealed revision. The node has no package host configured.
local function dependency(spec, t, native)
	if target.isDocker() then
		t:skip("the local client resolves and seals the package for the fixture node")
	end
	local node, project, host = t.auth_node(), t:tmp(), t:tmp()
	local cli, neoc = t.neocloud_bin(), t.neoc_bin()
	local name = if native then "multi" else "word"
	local source = `owner/{name}@v1.0.0`
	local packageTarget = node:get("/api/platform").data.target
	local function checked(argv, opts)
		local done = proc.run(argv, opts)
		spec.eq(done.code, 0, done.stderr)
		return (string.gsub(done.stdout, "%s+$", ""))
	end
	local version = string.match(checked({neoc, "--version"}), "[%d%.]+")
	local fixture = {"python3", proc.repo .. "/spec/neocloud/fixtures/package_release.py", host, name, version}
	if native then
		local library = nativeFixture.buildMultiLibrary(t:tmp(), t.neoc_abi())
		assert(library, "a C compiler is required for the published native package fixture")
		table.insert(fixture, library)
		table.insert(fixture, checked({neoc, "module", "check", library, "--name", name}))
	end
	checked(fixture)
	local port = helpers.free_port()
	local base = `http://127.0.0.1:{port}`
	local server = proc.spawn({"python3", "-m", "http.server", tostring(port), "--bind", "127.0.0.1", "--directory", host})
	t:cleanup(function()
		proc.signal(server, "TERM")
		proc.wait(server, 5)
	end)
	spec.ok(helpers.until_(function()
		return helpers.http("GET", base .. "/").status == 200
	end, 5, 0.05), "package fixture started")

	local app, other = node:unique("named"), node:unique("named-api")
	for _, id in {app, other} do
		spec.eq(node:deploy(id).status, 201)
	end
	local expression = if native then 'require("@multi")' else 'require("@word")'
	proc.write(project .. "/main.luau", 'require("@neocloud/http").on_request(function() return ' .. expression .. ' end)')
	local env = helpers.clean_env({ NEOC_GITHUB_URL = base, NEOC_GITHUB_API_URL = base, NEOC_BIN = neoc })
	local result = checked({cli, "install", source, "--app", app, "--url", node.url, "--token", node.api_token}, {cwd = project, env = env})
	checked({neoc, "build", "--target", packageTarget}, {cwd = project, env = env})
	local file = checked({"find", project .. "/dist", "-name", "*.app.ntar"})
	local bytes = proc.read(file)
	local function admit(id)
		return node:post("/api/installs", nil, {
			params = {app = id, name = source},
			headers = {["Content-Type"] = "application/vnd.neoc.app+ntar"}, data = bytes,
		})
	end
	local unknown = node:unique("absent")
	spec.eq(admit(unknown).status, 404)
	spec.eq(node:get("/api/apps").data.apps[unknown], nil)
	local api = admit(other)
	spec.eq(api.status, 201, api.text)
	spec.ok(string.find(result, api.data.revision, 1, true) ~= nil, result)
	for _, id in {app, other} do
		if native then
			local denied = node:wait_app(id, function(r) return r.status == 500 end)
			spec.ok(string.find(denied.text, name, 1, true) ~= nil, denied.text)
			spec.ok(node:post(`/api/apps/{id}/grants/{name}`).status < 300)
		end
		local wanted = if native then "multi" else "from the released package"
		spec.ok(node:wait_app(id, function(r) return r.status == 200 and r.text == wanted end), wanted)
	end
	local revision, grants = node:get("/api/apps").data.apps[app], node:grants(app).granted
	local fail = proc.run({cli, "install", "owner/missing@v1", "--app", app, "--url", node.url, "--token", node.api_token}, {cwd = project, env = env})
	spec.ok(fail.code ~= 0, fail.stdout)
	spec.eq(node:get("/api/apps").data.apps[app], revision)
	spec.eq(node:grants(app).granted, grants)
	if not native then
		local function install(id)
			return proc.run({cli, "install", source, "--app", id, "--url", node.url, "--token", node.api_token}, {cwd = project, env = env})
		end
		local absent = install(unknown)
		spec.ok(absent.code ~= 0 and string.find(absent.stderr, "404", 1, true) ~= nil, absent.stderr)
		spec.eq(node:get("/api/apps").data.apps[unknown], nil)

		-- A local build wrapper emits a checksum alongside the sealed app. The CLI must refuse ambiguous output.
		local bin = t:tmp()
		local checksum = bin .. "/neoc"
		proc.write(checksum, "#!/bin/sh\nset -eu\n" .. proc.quote(neoc)
			.. " \"$@\"\nif [ \"$1\" = build ]; then (cd \"$5\" && cksum ./*.app.ntar > checksums.txt); fi\n")
		checked({"chmod", "+x", checksum})
		env.NEOC_BIN = nil
		env.PATH = bin .. ":" .. env.PATH
		local ambiguous = install(app)
		spec.ok(ambiguous.code ~= 0 and string.find(ambiguous.stderr, "one sealed app", 1, true) ~= nil, ambiguous.stderr)
		spec.eq(node:get("/api/apps").data.apps[app], revision)
		spec.eq(node:grants(app).granted, grants)

		-- Pause the real CLI just before build so another operator can deploy while the CLI prepares its archive.
		local control = t:tmp()
		local ready, resume = control .. "/ready", control .. "/resume"
		local pause = control .. "/neoc"
		proc.write(pause, "#!/bin/sh\nif [ \"$1\" = build ]; then\n  touch " .. proc.quote(ready)
			.. "\n  while [ ! -f " .. proc.quote(resume) .. " ]; do sleep 0.05; done\nfi\nexec "
			.. proc.quote(neoc) .. " \"$@\"\n")
		checked({"chmod", "+x", pause})
		env.NEOC_BIN = pause
		t:cleanup(function() proc.write(resume, "") end)
		local installing = helpers.submit(proc.run, {cli, "install", source, "--app", app, "--url", node.url, "--token", node.api_token}, {cwd = project, env = env})
		spec.ok(helpers.until_(function() return proc.exists(ready) end, 15), "CLI reached build")
		local winner = node:deploy(app, {["main.luau"] = 'require("@neocloud/http").on_request(function() return "updated" end)'})
		proc.write(resume, "")
		spec.eq(winner.status, 201, winner.text)
		local stale = installing:result()
		spec.ok(stale.code ~= 0 and string.find(stale.stderr, "409", 1, true) ~= nil, stale.stderr)
		spec.eq(node:get("/api/apps").data.apps[app], winner.data.revision)
		spec.eq(node:grants(app).granted, grants)
	end
end

return function(spec)
	spec.test("only one concurrent dependency update from the same revision is admitted", { story = STORY, ac = 4 }, function(t)
		if target.isDocker() then
			t:skip("the dependency archives are sealed by the local CLI")
		end
		local node, app = released_app(t)
		local platform = node:get("/api/platform").data.target
		local version = string.match(proc.run({t.neoc_bin(), "--version"}).stdout, "[%d%.]+")
		local function archive(value)
			local dir = t:tmp()
			proc.write(dir .. "/loom.config.luau", 'return {package={name="paint", version="1.0.0"}, neoc={runtime="' .. version .. '", entry="main.luau"}}')
			proc.write(dir .. "/main.luau", 'require("@neocloud/http").on_request(function() return "' .. value .. '" end)')
			local build = proc.run({t.neoc_bin(), "build", "--target", platform}, {cwd = dir})
			spec.eq(build.code, 0, build.stderr)
			local file = proc.run({"find", dir .. "/dist", "-name", "*.app.ntar"})
			return proc.read((string.gsub(file.stdout, "%s+$", "")))
		end
		local function install(base, bytes)
			return node:post("/api/installs", nil, {
				params = {app = app, name = "team/colour", base_revision = base},
				headers = {["Content-Type"] = "application/vnd.neoc.app+ntar"}, data = bytes,
			})
		end
		local first = install("", archive("first"))
		spec.eq(first.status, 201, first.text)
		local base = first.data.revision
		local granted = node:post(`/api/apps/{app}/grants`, {modules={"@neocloud/http", "@neocloud/kv"}, by="cli"})
		spec.ok(granted.status < 300, granted.text)
		local grants = node:grants(app).granted
		local blue, green = archive("blue"), archive("green")
		local left, right = helpers.submit(install, base, blue), helpers.submit(install, base, green)
		local a, b = left:result(), right:result()
		local winner, loser, served = a, b, "blue"
		if b.status == 201 then winner, loser, served = b, a, "green" end
		spec.eq(winner.status, 201, winner.text)
		spec.eq(loser.status, 409, loser.text)
		spec.eq(install("", blue).status, 409)
		spec.eq(node:get("/api/apps").data.apps[app], winner.data.revision)
		spec.eq(node:grants(app).granted, grants)
		spec.eq(#node:get(`/api/apps/{app}/deployments`).data.revisions, 2)
		spec.ok(node:wait_app(app, function(r) return r.status == 200 and r.text == served end), served)

		local rolledBack = node:post(`/api/apps/{app}/rollback`, {revision = base})
		spec.eq(rolledBack.status, 200, rolledBack.text)
		local afterRollback = install(base, archive("after rollback"))
		spec.eq(afterRollback.status, 201, afterRollback.text)
		spec.eq(node:get("/api/apps").data.apps[app], afterRollback.data.revision)
	end)

	spec.test("the CLI and API install and serve a published Luau package", { story = STORY, ac = 3 }, function(t)
		dependency(spec, t, false)
	end)
	spec.test("a published native dependency loads on both installs after a grant", { story = STORY, ac = 3 }, function(t)
		dependency(spec, t, true)
	end)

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

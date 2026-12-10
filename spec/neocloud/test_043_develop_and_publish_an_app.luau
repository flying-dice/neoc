--!nocheck
-- Story 043: The bundled starter app runs in dev from its own folder.

local helpers = require("./helpers")
local proc = require("../harness/proc")
local target = require("../harness/target")

local STORY = { "neocloud", "043" }

return function(spec)
	spec.test("init followed by dev in the new folder serves the app and reloads on save", { story = STORY, ac = 1 }, function(t)
		if target.isDocker() then
			t:skip("the foreground dev CLI runs on the local target")
		end
		local root = t:tmp()
		local bin = t.neocloud_bin()
		local name = "bdd-hello"
		local init = proc.run({ bin, "init", name }, { cwd = root, env = helpers.clean_env() })
		spec.eq(init.code, 0, init.stderr)

		local app = `{root}/{name}`
		local port = helpers.free_port()
		local dev = proc.spawn({ bin, "dev", "--listen", `127.0.0.1:{port}` }, { cwd = app, env = helpers.clean_env() })
		t:cleanup(function()
			if proc.alive(dev) then
				proc.signal(dev, "TERM")
				if proc.wait(dev, 30) == nil then
					proc.signal(dev, "KILL")
					proc.wait(dev, 10)
				end
			end
		end)

		local url = `http://127.0.0.1:{port}/apps/{name}/`
		local function version_is(wanted)
			local response = helpers.http("GET", url, { timeout = 5 })
			return response.status == 200 and type(response.data) == "table" and response.data.version == wanted
		end
		spec.ok(helpers.until_(function()
			return version_is("v1")
		end, 90, 0.5), proc.stdout(dev) .. proc.stderr(dev))

		local main = `{app}/main.luau`
		local changed, count = string.gsub(proc.read(main), 'local VERSION = "v1"', 'local VERSION = "v2"', 1)
		spec.eq(count, 1, "the hello template has a version to edit")
		proc.write(main, changed)
		spec.ok(helpers.until_(function()
			return version_is("v2")
		end, 10, 0.1), proc.stdout(dev) .. proc.stderr(dev))
	end)

	spec.test("a release archive from the generated app installs by name", { story = STORY, ac = 2 }, function(t)
		if target.isDocker() then
			t:skip("the app is scaffolded by the local CLI before it is archived")
		end
		local root = t:tmp()
		local node, host = t.source_node(), t.hosts()
		local app = node:unique("authored")
		local init = proc.run({ t.neocloud_bin(), "init", app }, { cwd = root, env = helpers.clean_env() })
		spec.eq(init.code, 0, init.stderr)

		local archive = `{root}/hello.tar.gz`
		local tar = proc.run({ "tar", "-czf", archive, "-C", `{root}/{app}`, "main.luau", "neocloud.json", "public" })
		spec.eq(tar.code, 0, tar.stderr)
		host:publish("v1.0.0", { ["hello.tar.gz"] = proc.read(archive) })
		local source = node:put(`/api/apps/{app}/source`, {
			kind = "github",
			url = host.gh_origin,
			token = host.GH_TOKEN,
			location = "acme/apps",
			asset = "hello.tar.gz",
			auto_deploy = false,
		})
		spec.eq(source.status, 200, source.text)

		local installed = node:post("/api/installs", { name = app })
		spec.ok(installed.status >= 200 and installed.status < 300, installed.text)
		if helpers.view(node, app).live == nil then
			local accepted = node:post(`/api/apps/{app}/source/releases/v1.0.0/accept`)
			spec.eq(accepted.status, 201, accepted.text)
		end
		local served = node:wait_app(app, function(response)
			return response.status == 200
		end)
		spec.eq(served.data.version, "v1")
	end)
end

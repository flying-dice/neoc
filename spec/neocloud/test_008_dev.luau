--!nocheck
-- Story 008: Develop with a local node that redeploys on save (port of test_008_dev.py).

local helpers = require("./helpers")
local target = require("../harness/target")
local proc = require("../harness/proc")
local spec = require("../harness/spec")

local STORY = { "neocloud", "008" }
local HTTP, clean_env, free_port, manifest, routed, until_, write_tree = helpers.HTTP, helpers.clean_env, helpers.free_port, helpers.manifest, helpers.routed, helpers.until_, helpers.write_tree

-- the module-scoped `dev` fixture of the Python file: `neocloud dev devapp` started once, on first use, stopped at the end
local dev: any = nil

local function devOut(d: any): string
	return proc.stdout(d.bg) .. proc.stderr(d.bg)
end

local function devGet(d: any, path: string): any
	return helpers.http("GET", d.url .. path, { timeout = 10 })
end

local function devStop(d: any)
	if proc.alive(d.bg) then
		proc.signal(d.bg, "TERM")
		if proc.wait(d.bg, 30) == nil then
			proc.signal(d.bg, "KILL")
			proc.wait(d.bg, 10)
		end
	end
end

local function getDev(t: any): any
	if target.isDocker() then
		t:skip(
			"docker target: `neocloud dev` is the laptop mode (a foreground process with a downloaded embedded Postgres "
				.. "that watches host folders on save); the images run `serve`. The local target covers it"
		)
	end
	if dev ~= nil then
		return dev
	end
	local root = `{proc.scratch()}/session/dev`
	proc.mkdirp(root)
	local app = write_tree(`{root}/devapp`, {
		["main.luau"] = routed(
			[[
          if req.path == "/" then return "v1" end
          if req.path == "/log" then print("hello from the dev app") return "logged" end
          if req.path == "/kv" then require("neocloud:kv").put("a", 1) return "kv" end]],
			"local _ = 1"
		),
		["neocloud.json"] = manifest({ apis = { "neocloud:http", "neocloud:kv" } }),
	})
	local port = free_port()
	local d = {
		cwd = root,
		port = port,
		url = `http://127.0.0.1:{port}`,
		app_dir = app,
	}
	d.bg = proc.spawn({ t.neocloud_bin(), "dev", "devapp", "--listen", `127.0.0.1:{port}` }, { cwd = root, env = clean_env() })
	spec.onExit(function()
		devStop(d)
	end)
	spec.ok(
		until_(function()
			return spec.contains(devOut(d), "/apps/devapp/")
		end, 90, 0.5),
		"dev never printed the app's URL:\n" .. devOut(d)
	)
	spec.ok(
		until_(function()
			return devGet(d, "/apps/devapp/").status == 200
		end, 30),
		devOut(d)
	)
	dev = d
	return d
end

return function(spec)
	spec.test("dev starts a node with a local database deploys the folder and prints the url", { story = STORY, ac = 1 }, function(t)
		-- `neocloud dev <dir>…` starts a node with an embedded database in `./.neocloud`, deploys each folder and prints
		-- each app's URL.
		local d = getDev(t)
		spec.ok(proc.isDir(`{d.cwd}/.neocloud`))
		spec.has(devOut(d), "/apps/devapp/")
		spec.eq(devGet(d, "/apps/devapp/").text, "v1")
	end)

	spec.test("saving a file redeploys within two seconds", { story = STORY, ac = 2 }, function(t)
		-- Saving a file redeploys that app within 2 seconds.
		local d = getDev(t)
		local main = `{d.app_dir}/main.luau`
		proc.write(main, spec.replace(proc.read(main), '"v1"', '"v2"'))
		local began = proc.clock()
		spec.ok(
			until_(function()
				return devGet(d, "/apps/devapp/").text == "v2"
			end, 8, 0.1),
			devOut(d)
		)
		local took = proc.clock() - began
		spec.ok(took <= 2.0 + 0.5, string.format("took %.1f s", took))
	end)

	spec.test("the apps logs stream into the terminal", { story = STORY, ac = 3 }, function(t)
		-- The apps' logs stream into the terminal.
		local d = getDev(t)
		spec.eq(devGet(d, "/apps/devapp/log").text, "logged")
		spec.ok(
			until_(function()
				return spec.contains(devOut(d), "hello from the dev app")
			end, 10),
			devOut(d)
		)
	end)

	spec.test("everything the app declares is granted and recorded as dev", { story = STORY, ac = 4 }, function(t)
		-- Everything the app declares is granted in this mode ...
		local d = getDev(t)
		spec.eq(devGet(d, "/apps/devapp/kv").text, "kv")
		local hist = helpers.http("GET", d.url .. "/api/apps/devapp/grants-history", { timeout = 10 }).data.history
		local modules = {}
		for _, e in hist do
			if e.by == "dev" then
				modules[e.module] = true
			end
		end
		spec.ok(modules["neocloud:http"] and modules["neocloud:kv"], hist)
	end)

	spec.test("the output says everything is granted", { story = STORY, ac = 4 }, function(t)
		-- ...and the output says so.
		local d = getDev(t)
		spec.has(string.lower(devOut(d)), "grant", devOut(d))
	end)
end

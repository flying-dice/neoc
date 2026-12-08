--!nocheck
-- Story 003: Deploy an app from a folder (port of test_003_deploy_folder.py).

local helpers = require("./helpers")
local proc = require("../harness/proc")

local STORY = { "neocloud", "003" }
local HTTP, echo_app, manifest, write_tree, clean_env = helpers.HTTP, helpers.echo_app, helpers.manifest, helpers.write_tree, helpers.clean_env

--- A folder `name` under `base` holding `main.luau` (and `neocloud.json` when `mf` is given).
local function appDir(base: string, name: string, mf: string?, code: string?): string
	local files = { ["main.luau"] = code or echo_app("hi from a folder") }
	if mf ~= nil then
		files["neocloud.json"] = mf
	end
	return write_tree(`{base}/{name}`, files)
end

--- `neocloud <args>` with the given environment (`subprocess.run(..., env=clean_env(...))`).
local function run(bin: string, args: { string }, extraEnv: { [string]: string }?): any
	local cmd = { bin }
	for _, a in args do
		table.insert(cmd, a)
	end
	return proc.run(cmd, { env = clean_env(extraEnv), timeout = 120 })
end

local function apps(node: any): any
	return node:get("/api/apps").data.apps
end

return function(spec)
	spec.test("deploy makes the app live and prints its url", { story = STORY, ac = 1 }, function(t)
		-- `neocloud deploy <dir>` makes the app live and prints the app's URL.
		local node = t.node()
		local name = node:unique("folder")
		local d = appDir(t:tmp(), name, manifest({ apis = HTTP }))
		local r = node:cli({ "deploy", d, "--grant-declared" })
		spec.eq(r.returncode, 0, r.stderr)
		spec.has(r.stdout .. r.stderr, `{node.url}/apps/{name}/`)
		spec.eq(node:app(name).data, "hi from a folder")
	end)

	local refused = {
		{ "{ not json", nil },
		{ manifest({ apis = { "neocloud:http", "@neoc/compile" } }), "@neoc/compile" },
		{ manifest({ apis = { "@neoc/json", "@neoc/json" } }), "@neoc/json" },
	}
	for i, case in refused do
		local mf, fragment = case[1], case[2]
		spec.test(`an invalid manifest or module is refused with the reason [{i}]`, { story = STORY, ac = 2 }, function(t)
			-- The deploy is refused, with the reason, when the manifest is invalid, names a module NeoCloud does not offer, or
			-- lists a module twice.
			local node = t.node()
			local name = node:unique("refused")
			local r = node:cli({ "deploy", appDir(t:tmp(), name, mf) })
			spec.ne(r.returncode, 0)
			local msg = r.stderr .. r.stdout
			spec.ok(spec.trim(msg) ~= "", r)
			if fragment then
				spec.has(msg, fragment)
			end
			spec.eq(apps(node)[name], nil, "a refused deploy must not create the app")
		end)
	end

	spec.test("a label appears on the revision", { story = STORY, ac = 3 }, function(t)
		-- A deploy label can be given and appears on the revision.
		local node = t.node()
		local name = node:unique("label")
		local r = node:cli({ "deploy", appDir(t:tmp(), name, manifest({ apis = HTTP })), "-l", "spring-release" })
		spec.eq(r.returncode, 0, r.stderr)
		local revs = node:get(`/api/apps/{name}/deployments`).data.revisions
		spec.eq(revs[1].label, "spring-release")
	end)

	spec.test("the command works with url and token flags or their environment variables", { story = STORY, ac = 4 }, function(t)
		-- The command works against any node with `--url` and `--token`, or their environment variables.
		local auth = t.auth_node()
		local bin = auth.binary
		local name = auth:unique("remote")
		local d = appDir(t:tmp(), name, manifest({ apis = HTTP }))
		local flags = run(bin, { "deploy", d, "--url", auth.url, "--token", auth.token })
		spec.eq(flags.code, 0, flags.stderr)
		local name2 = auth:unique("remote")
		local d2 = appDir(t:tmp(), name2, manifest({ apis = HTTP }))
		local env = run(bin, { "deploy", d2 }, { NEOCLOUD_URL = auth.url, NEOCLOUD_TOKEN = auth.token })
		spec.eq(env.code, 0, env.stderr)
		local bad = run(bin, { "deploy", d2, "--url", auth.url, "--token", "wrong" })
		spec.ne(bad.code, 0)
	end)

	spec.test("the name is app in the manifest otherwise the folder", { story = STORY, ac = 5 }, function(t)
		-- The app's name is `app` in the manifest, otherwise the folder's (or file's) name.
		local node = t.node()
		local named = node:unique("named")
		local tmp = t:tmp()
		local d = appDir(tmp, "some-folder-name", manifest({ app = named, apis = HTTP }))
		spec.eq(node:cli({ "deploy", d }).returncode, 0)
		spec.ok(apps(node)[named] ~= nil)
		local folder = node:unique("byfolder")
		spec.eq(node:cli({ "deploy", appDir(tmp, folder, manifest({ apis = HTTP })) }).returncode, 0)
		spec.ok(apps(node)[folder] ~= nil)
		spec.eq(apps(node)["some-folder-name"], nil)
	end)

	local bads = { "Notes", "-lead", "trail-", "under_score", string.rep("a", 49), "has space" }
	for i, bad in bads do
		spec.test(`a bad app name is refused with what to change [{i}]`, { story = STORY, ac = 5 }, function(t)
			-- ...a name that is not lowercase letters, digits and inner hyphens (48 at most) is refused with what to change.
			local node = t.node()
			local d = appDir(t:tmp(), `scratch-{i}`, manifest({ app = bad, apis = HTTP }))
			local r = node:cli({ "deploy", d })
			spec.ne(r.returncode, 0)
			local out = r.stderr .. r.stdout
			spec.ok(spec.contains(out, "can't be an app name") or spec.contains(string.lower(out), "app name"), r)
			spec.eq(apps(node)[bad], nil)
			-- `node.deploy(bad)`: requests percent-encodes the name in the path, curl does not
			local encoded = string.gsub(bad, "[^%w%-_%.~]", function(c)
				return string.format("%%%02X", string.byte(c))
			end)
			local dr = node:post(`/api/apps/{encoded}/deployments`, {
				files = helpers.obj({ ["main.luau"] = helpers.HELLO_OK }),
				apis = HTTP,
				grant_declared = true,
			})
			spec.ok(dr.status == 400 or dr.status == 404 or dr.status == 422, dr)
		end)
	end

	spec.test("inner hyphens and forty eight characters are fine", { story = STORY, ac = 5 }, function(t)
		-- ...lowercase letters, digits and inner hyphens (48 at most).
		local node = t.node()
		local name = "a1-" .. string.rep("b", 45)
		spec.eq(#name, 48)
		spec.eq(node:deploy(name).status, 201)
	end)
end

--!nocheck
-- Story 009: Start an app from a template.

local helpers = require("./helpers")
local proc = require("../harness/proc")

local STORY = { "neocloud", "009" }
local TEMPLATES = { "hello" }

local function init(binary: string, cwd: string, ...: string)
	local argv = { binary, "init" }
	for _, a in { ... } do
		table.insert(argv, a)
	end
	return proc.run(argv, { cwd = cwd, env = helpers.clean_env({ HOME = cwd }) })
end

return function(spec)
	spec.test("init writes the hello template and -t picks one by name", { story = STORY, ac = 1 }, function(t)
		-- `neocloud init <dir>` writes the hello template; `-t` picks a bundled template by name.
		local bin, tmp = t.neocloud_bin(), t:tmp()
		local r = init(bin, tmp, "myhello")
		spec.eq(r.code, 0, r.stderr)
		spec.ok(proc.exists(`{tmp}/myhello/main.luau`) and proc.exists(`{tmp}/myhello/neocloud.json`))
		spec.has(proc.read(`{tmp}/myhello/main.luau`), "kv")
		for _, tpl in TEMPLATES do
			r = init(bin, tmp, "from-" .. tpl, "-t", tpl)
			spec.eq(r.code, 0, tpl .. " " .. r.stderr)
			spec.ok(proc.exists(`{tmp}/from-{tpl}/main.luau`), tpl)
		end
		spec.ok(proc.isDir(`{tmp}/from-hello/public`))
		spec.ne(init(bin, tmp, "x", "-t", "no-such-template").code, 0)
	end)

	spec.test("the node lists the bundled templates", { story = STORY, ac = 1 }, function(t)
		-- ...the one template is `hello`: test fixtures are not offered as templates.
		local listed = table.clone(t.node():get("/api/templates").data.templates)
		table.sort(listed)
		local expected = table.clone(TEMPLATES)
		table.sort(expected)
		spec.eq(listed, expected)
	end)

	for _, template in TEMPLATES do
		spec.test(`the written app deploys without changes [{template}]`, { story = STORY, ac = 2 }, function(t)
			-- The written app deploys without changes (`neocloud deploy --grant-declared` leaves nothing pending).
			local node, tmp = t.node(), t:tmp()
			local name = node:unique("t-" .. template)
			spec.eq(init(t.neocloud_bin(), tmp, name, "-t", template).code, 0)
			local r = node:cli({ "deploy", `{tmp}/{name}`, "--grant-declared" })
			spec.eq(r.returncode, 0, r.stderr)
			local g = node:grants(name)
			spec.ok(#g.pending == 0 and #g.granted > 0, g)
			local got = node:app(name)
			-- served: a template's own 404 is an answer; 502/500 is a broken template
			spec.ok(got.status == 200 or got.status == 404, got)
		end)
	end

	spec.test("templates ship inside the binary", { story = STORY, ac = 3 }, function(t)
		-- The templates ship inside the binary, with no network needed: init talks to no node and needs no source tree.
		local tmp = t:tmp()
		local r = proc.run({ t.neocloud_bin(), "init", "offline" }, {
			cwd = tmp,
			env = helpers.clean_env({ HOME = tmp, http_proxy = "http://127.0.0.1:9", https_proxy = "http://127.0.0.1:9" }),
		})
		spec.eq(r.code, 0, r.stderr)
	end)

	spec.test("a folder with files is refused unless forced and the folder names the app", { story = STORY, ac = 4 }, function(t)
		-- A folder that already has files is refused unless `--force` is given, and the folder's name is the app's name.
		local bin, node, tmp = t.neocloud_bin(), t.node(), t:tmp()
		local d = `{tmp}/taken-name`
		proc.mkdirp(d)
		proc.write(`{d}/keep.txt`, "mine")
		local r = init(bin, tmp, "taken-name")
		spec.ok(r.code ~= 0 and spec.trim(r.stderr) ~= "", r)
		spec.ok(not proc.exists(`{d}/main.luau`))
		spec.eq(init(bin, tmp, "taken-name", "--force").code, 0)
		spec.ok(proc.exists(`{d}/main.luau`) and proc.read(`{d}/keep.txt`) == "mine")
		local name = node:unique("named-by-folder")
		spec.eq(init(bin, tmp, name).code, 0)
		spec.eq(node:cli({ "deploy", `{tmp}/{name}`, "--grant-declared" }).returncode, 0)
		local apps = node:get("/api/apps").data.apps
		spec.ok(apps[name] ~= nil, apps) -- a mapping: `in` tests the keys
	end)
end

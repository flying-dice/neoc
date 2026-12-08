--!nocheck
-- examples/neocloud-demo on a node, as its README says: bundled with neoc (the Luau library text_utils pulled in
-- through LUA_PATH), deployed with its declared modules granted, and served. (It loaded the native fast_hash from the
-- node's LUA_CPATH until NEOC-728 retired that lookup; a native module comes back with the app's .app.ntar, NEOC-768.)
-- The neoc side of the examples is spec/neoc/test_examples.luau.

local helpers = require("./helpers")
local json = require("@std/json")
local nat = require("../harness/native")
local proc = require("../harness/proc")

--- A copy of examples/ in the sandbox, without any build output.
local function examples(sandbox: any): string
	local copy = sandbox.work .. "/examples"
	proc.mkdirp(copy)
	local done = proc.sh(`cd {proc.quote(nat.EXAMPLES)} && tar --exclude=target -cf - . | (cd {proc.quote(copy)} && tar -xf -)`)
	assert(done.code == 0, "copying examples/ failed:\n" .. done.stderr)
	return copy
end

return function(spec)
	spec.test(
		"neocloud demo serves with its luau library bundled",
		{ story = { "neocloud", "004" }, ac = 1 },
		function(t)
			-- The same app deployed as a folder, a `.zip`, a `.tar.gz` or a bundle file gives the same live app: here the
			-- bundle file `neoc bundle` writes, with the Luau library it pulled in through `LUA_PATH`.
			local sandbox = t.sandbox()
			local demo = examples(sandbox)
			local bundle = sandbox.root .. "/neocloud-demo.luau"
			local res = sandbox:neoc({ "bundle", "main.luau", "-o", bundle }, { cwd = demo .. "/neocloud-demo", env = { LUA_PATH = "../text_utils/?.luau;;" } })
			spec.eq(res.code, 0, res)

			local node = t.node()
			local manifest = helpers.plain(json.deserialize(proc.read(demo .. "/neocloud-demo/neocloud.json")))
			local app = node:unique("demo")
			local r = node:deploy(app, { ["main.luau"] = proc.read(bundle) }, { apis = manifest.apis })
			spec.ok(r.status == 201 and (r.data.pending == nil or #r.data.pending == 0), r)
			local answer = node:wait_app(app, function(x)
				return x.status == 200
			end, "/?title=H%C3%A9llo%2C%20W%C3%B6rld!%20and%20more")
			spec.ok(answer ~= nil)
			local body = answer.data
			spec.ok(body.slug == "hello-world-and-more" and body.words == 4 and body.short == "Héllo, …", spec.show(body))
			spec.ok(body.hash == nil and body.shard == nil, spec.show(body))
		end
	)
end

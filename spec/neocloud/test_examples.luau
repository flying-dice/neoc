--!nocheck
-- examples/neocloud-demo on a node, as its README says: bundled with neoc (the Luau library text_utils pulled in
-- through LUA_PATH), deployed with its declared modules granted, and served with fast_hash, a native library the operator
-- installed on the node's LUA_CPATH. The neoc side of the examples is spec/neoc/test_examples.luau.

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
		"neocloud demo serves with its luau library bundled and the native one from the node",
		{ story = { "neocloud", "014" }, ac = { 1, 3 }, tags = { "native" } },
		function(t)
			-- A library whose file name matches a template in the node's `LUA_CPATH` is offered as a native module after the
			-- node starts; a native module is granted and declared like any other module.
			local sandbox = t.sandbox()
			local example_libs = t.example_libs()
			local demo = examples(sandbox)
			local bundle = sandbox.root .. "/neocloud-demo.luau"
			local res = sandbox:neoc({ "bundle", "main.luau", "-o", bundle }, { cwd = demo .. "/neocloud-demo", env = { LUA_PATH = "../text_utils/?.luau;;" } })
			spec.eq(res.code, 0, res)

			local modules = sandbox.root .. "/modules" -- how an operator installs a native module: a folder on the node's LUA_CPATH
			proc.mkdirp(modules)
			proc.copy(example_libs["fast_hash"], `{modules}/fast_hash.{nat.ext()}`)
			local node = t.fresh_node("spec-demo", { native_modules = modules })
			local natives = node:get("/api/platform").data.modules.native
			spec.ok(table.find(natives, "fast_hash") ~= nil or natives["fast_hash"] ~= nil, spec.show(natives))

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
			spec.ok(body.shard >= 1 and body.shard <= 8 and #body.hash == 16, spec.show(body))
			local hello = node:app(app, "/?title=hello").data
			spec.eq(hello.hash, "9555e8555c62dcfd", hello) -- what neoc computes for the same text
		end
	)
end

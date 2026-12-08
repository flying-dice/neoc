--!nocheck
-- Story 025: Workers never get more than the script that started them.

local embedding = require("../harness/embedding")
local runner = require("../harness/runner")

local STORY = { "neoc", "025" }
local flat, PROMPT_END = runner.flat, runner.PROMPT_END

local GLOBALS = {
	"load", "loadstring", "dofile", "loadfile", "getfenv", "setfenv", "newproxy", "module", "collectgarbage",
	"gcinfo", "io", "os", "debug", "utf8", "string.dump", "coroutine.close",
}
local REMOVED = { "load", "loadstring", "dofile", "loadfile", "getfenv", "setfenv", "module", "io", "string.dump" }

local function spawnScript(worker: string, after: string?): string
	return 'local thread = require("@neoc/thread")\nlocal h = thread.spawn([[\n'
		.. worker
		.. "\n]])\nlocal r, e = pcall(function() return h:await() end)\n"
		.. (after or "")
end

return function(spec)
	-- A worker can load exactly the modules the run allowed (flags, `neoc.json`, the trust store, answers so far) and no others.
	spec.test("a worker can load exactly the modules the run allowed", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("neoc.json", '{ "allow": ["@neoc/text"] }')
		local worker = 'for _, m in ipairs({"@neoc/json", "@neoc/text", "@neoc/fs"}) do print("worker", m, (pcall(require, m))) end'
		sandbox:write("main.luau", spawnScript(worker))
		local res = sandbox:run({ "--allow", "@neoc/thread,@neoc/json", "main.luau" })
		spec.eq(res.code, 0, res)
		spec.eq(spec.lines(res.stdout), { "worker\t@neoc/json\ttrue", "worker\t@neoc/text\ttrue", "worker\t@neoc/fs\tfalse" }, res)
	end)

	-- A module a worker requires that is not allowed is asked about or refused as for the script, with the call site.
	spec.test("a module a worker requires unallowed is refused with the call site", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		local worker = 'local ok, err = pcall(require, "@neoc/fs")\nprint(tostring(err))'
		sandbox:write("main.luau", spawnScript(worker))
		local res = sandbox:run({ "--allow", "@neoc/thread", "main.luau" })
		spec.eq(res.code, 0, res)
		local out = flat(res.stdout)
		spec.ok(
			spec.contains(out, 'permission denied for module "@neoc/fs"') and spec.contains(out, "Add") and spec.contains(out, "--allow @neoc/fs")
		)
		-- at a terminal it asks, naming the module and the worker's call site
		sandbox:write("main2.luau", spawnScript('local fs = require("@neoc/fs")\nprint("worker loaded")'))
		local r = sandbox:tty({ "run", "--allow", "@neoc/thread", "main2.luau" }, { typed = { "o" } })
		spec.ok(spec.contains(r.prompt, "neoc wants to load @neoc/fs") and spec.contains(r.prompt, "thread:worker:1"), r) -- the worker's chunk and line
		spec.ok(r.status == 0 and spec.contains(r.text, "worker loaded"), r)
	end)

	-- An answer given for a worker (allow once, allow always, no) holds for the script and every other worker for the rest
	-- of the run.
	for _, c in { { "o", true, "once" }, { "a", true, "always" }, { "n", false, "no" } } do
		local answer, allowed = c[1], c[2]
		spec.test(`an answer given for a worker holds for the script and other workers [{c[3]}]`, { story = STORY, ac = 3 }, function(t)
			local sandbox = t.sandbox()
			sandbox:write(
				"main.luau",
				'local thread = require("@neoc/thread")\n'
					.. 'local a = thread.spawn([[ print("first worker", (pcall(require, "@neoc/fs"))) ]])\n'
					.. "a:await()\n"
					.. 'local b = thread.spawn([[ print("second worker", (pcall(require, "@neoc/fs"))) ]])\n'
					.. "b:await()\n"
					.. 'print("script", (pcall(require, "@neoc/fs")))'
			)
			-- a second prompt would show a second prompt mark
			local r = sandbox:tty({ "run", "--allow", "@neoc/thread", "main.luau" }, { typed = { answer } })
			spec.ok(spec.count(r.text, PROMPT_END) == 1 and r.status == 0, r)
			local word = if allowed then "true" else "false"
			spec.ok(
				spec.contains(r.text, "first worker\t" .. word)
					and spec.contains(r.text, "second worker\t" .. word)
					and spec.contains(r.text, "script\t" .. word),
				r
			)
		end)
	end

	-- A worker finds Luau files and native libraries as its parent does, and is subject to the same unsafe-globals removal.
	spec.test("a worker finds luau files as its parent does and has the same globals removed", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("shared_mod.luau", 'return "found by the worker"')
		-- Lute's built-ins (newproxy, gcinfo, os, debug, utf8, coroutine.close) and neoc's collectgarbage (decision 038) stay;
		-- the worker must see exactly what its parent sees.
		local typeofs = {}
		for _, name in GLOBALS do
			table.insert(typeofs, `typeof({name})`)
		end
		local globals = table.concat(typeofs, ", ")
		local worker = 'print(require("shared_mod"))\n' .. `print({globals})\n` .. "print(package.path)"
		sandbox:write("main.luau", spawnScript(worker, `print({globals})`))
		local res = sandbox:run({ "--allow", "@neoc/thread", "main.luau" }, { env = { LUA_PATH = "./?.luau" } })
		local lines = spec.lines(res.stdout)
		spec.ok(res.code == 0 and lines[1] == "found by the worker", res)
		local values = spec.split(lines[2], "\t")
		spec.eq(lines[2], lines[4], res) -- the worker has the parent's globals, no more and no fewer
		local nils = {}
		for i, name in GLOBALS do
			if values[i] == "nil" then
				table.insert(nils, name)
			end
		end
		spec.eq(nils, REMOVED, res)
		spec.eq(lines[3], "./?.luau") -- LUA_PATH reaches the worker too
	end)

	-- ...and native libraries.
	spec.test("a worker finds native libraries as its parent does", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local native_libs = t.native_libs()
		sandbox:putNative(native_libs:good())
		local worker = 'print(require("./hello_native").add(2, 2))'
		sandbox:write("main.luau", spawnScript(worker))
		local res = sandbox:run({ "--allow", "@neoc/thread,hello_native", "main.luau" })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "4", res)
	end)

	-- A worker of an embedder is built with the embedder's own choices (Embed the runtime, story 019).
	spec.test("a worker of an embedder is built with the embedders choices", { story = STORY, ac = 5 }, function(t)
		embedding.check(t, "worker_inherits_embedding_choices")
	end)
end

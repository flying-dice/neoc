--!nocheck
-- Story 010: Use a native module.

local proc = require("../harness/proc")
local runner = require("../harness/runner")
local nat = require("../harness/native")

local STORY = { "neoc", "010" }
local EXT = nat.ext()
local flat = runner.flat

--- Where cargo leaves a library: ./target/release/lib<name>.<ext>, with no copy step.
local function installCargoOutput(sandbox: any, libs: any)
	proc.copy(libs:good(), `{sandbox.work}/target/release/{libs:filename()}`)
end

return function(spec)
	spec.test("require opens cargos own output through a luaurc alias", { story = STORY, ac = 1, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		installCargoOutput(sandbox, libs)
		sandbox:write(".luaurc", '{ "aliases": { "hello_native": "./target/release/libhello_native" } }')
		local res = sandbox:script('local m = require("@hello_native")\nprint(m.greet("neoc"), m.add(2, 3))', { "--allow", "hello_native" })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "hello, neoc\t5", res)
	end)

	spec.test("the entry is the file name and a hyphen drops the prefix", { story = STORY, ac = 2, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		t.native_libs()
		local multi = t.multi_library()
		for _, stem in { "a_b", "v1-b_c" } do
			proc.copy(multi, `{sandbox.work}/lib/{stem}.{EXT}`)
		end
		local res = sandbox:script('print(require("./lib/a_b"))\nprint(require("./lib/v1-b_c"))', { "--allow", "a_b,v1-b_c" })
		spec.eq(res.code, 0, res)
		spec.eq(spec.words(res.stdout), { "a_b", "b_c" }, res)
		local denied = sandbox:script('print(require("./lib/v1-b_c"))', { "--allow", "b_c" }) -- asked for the file's name
		spec.ok(denied.code == 1 and spec.contains(denied.output, 'permission denied for module "v1-b_c"'), denied)
	end)

	spec.test("a bare name finds no library whatever lua cpath or package cpath say and says how to add the alias", { story = STORY, ac = 3, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		sandbox:putNative(libs:good())
		local env = { LUA_CPATH = "./?.so;./?.dylib" }
		local res = sandbox:script('print(package.cpath, #package.loaders)\nrequire("hello_native")', { "--allow", "hello_native" }, { env = env })
		spec.eq(res.code, 1, res)
		spec.eq(spec.lines(res.stdout)[1], "nil\t2", res)
		spec.has(res.flat_stderr, "module 'hello_native' not found", res)
		spec.has(res.flat_stderr, "if 'hello_native' is a native library, it is not found by its bare name", res)
		spec.has(res.flat_stderr, 'add { "aliases": { "hello_native":', res)
		spec.has(res.flat_stderr, 'to the .luaurc of your project and require("@hello_native"), or require it by its relative path', res)
		local assigned = sandbox:script('package.cpath = "./?.so;./?.dylib"\nprint(pcall(require, "hello_native"))', { "--allow", "hello_native" })
		spec.eq(assigned.code, 0, assigned)
		spec.startsWith(assigned.stdout, "false", assigned)
	end)

	spec.test("loadlib opens an entry directly and star only links", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		sandbox:putNative(libs:good())
		local res = sandbox:script(
			'local lib = "./hello_native.' .. EXT .. '"\n'
				.. 'local f = package.loadlib(lib, "luaopen_hello_native")\nprint(type(f), f().add(4, 5))\n'
				.. 'print(package.loadlib(lib, "*"))\n'
				.. 'local nf, msg, where = package.loadlib(lib, "luaopen_nothing_here")\nprint(nf, where)',
			{ "--allow", "hello_native" }
		)
		spec.eq(res.code, 0, res)
		spec.eq(spec.lines(res.stdout), { "function\t9", "true", "nil\tinit" }, res)
	end)

	for _, how in { "flag", "neoc.json" } do
		spec.test(`a native library is allowed by bare name [{how}]`, { story = STORY, ac = 5, tags = { "native" } }, function(t)
			local sandbox = t.sandbox()
			local libs = t.native_libs()
			sandbox:putNative(libs:good())
			sandbox:write("main.luau", 'print(require("./hello_native").add(1, 1))')
			local res
			if how == "flag" then
				res = sandbox:run({ "--allow", "hello_native", "main.luau" })
			else
				sandbox:write("neoc.json", '{ "allow": ["hello_native"] }')
				res = sandbox:run({ "main.luau" })
			end
			spec.ok(res.code == 0 and spec.trim(res.stdout) == "2", res)
		end)
	end

	spec.test("allow always at the native prompt records the bare name", { story = STORY, ac = 5, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		sandbox:putNative(libs:good())
		sandbox:write("main.luau", 'print(require("./hello_native").add(1, 1))')
		local r = sandbox:tty({ "run", "main.luau" }, { typed = { "a" } })
		spec.has(flat(r.prompt), `neoc wants to load native module hello_native (hello_native.{EXT})`, r)
		spec.eq(r.status, 0, r)
		spec.eq(spec.json.deserialize(sandbox:read("neoc.json")), { allow = { "hello_native" } })
		spec.eq(sandbox:run({ "main.luau" }).code, 0)
		-- a path as the script reached it keeps its folders: only the leading ./ goes
		installCargoOutput(sandbox, libs)
		sandbox:write("neoc.json", '{ "allow": [] }')
		sandbox:write("deep.luau", 'require("./target/release/libhello_native")')
		local deep = sandbox:tty({ "run", "deep.luau" }, { typed = { "n" } })
		spec.has(flat(deep.prompt), `(target/release/libhello_native.{EXT})`, deep)
	end)

	spec.test("permission is asked before the library is opened for require and loadlib", { story = STORY, ac = 6, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		t.native_libs()
		local ctor = t.ctor_library()
		proc.copy(ctor, `{sandbox.work}/ctor_lib.{EXT}`)
		local mark = sandbox.root .. "/mark"
		local env = { NEOC_SPEC_MARK = mark }
		local req = sandbox:script('print(pcall(require, "./ctor_lib"))', nil, { env = env })
		spec.ok(spec.contains(req.output, "permission denied") and not proc.exists(mark), req) -- asked first, opened never
		local lib = sandbox:script('print(pcall(package.loadlib, "./ctor_lib.' .. EXT .. '", "*"))', nil, { env = env })
		spec.ok(spec.contains(lib.output, "permission denied") and not proc.exists(mark), lib)
		-- allowed under its bare name (the same for both), the file is read next: it is no neoc module, so it is never opened
		local allowed = sandbox:script('print(package.loadlib("./ctor_lib.' .. EXT .. '", "*"))', { "--allow", "ctor_lib" }, { env = env })
		spec.ok(spec.contains(flat(allowed.output), "is not a neoc module") and not proc.exists(mark), allowed)
	end)

	spec.test("loadlib asks under the same name as require", { story = STORY, ac = 6, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		proc.copy(libs:good(), `{sandbox.work}/{libs:filename()}`)
		local res = sandbox:script('print(package.loadlib("./' .. libs:filename() .. '", "luaopen_hello_native"))', { "--allow", "hello_native" })
		spec.eq(res.code, 0, res)
	end)

	spec.test("a rust panic is a lua error not an abort", { story = STORY, ac = 7, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		t.native_libs()
		sandbox:putNative(t.panic_library())
		local res = sandbox:script(
			'local m = require("./hello_native")\nprint(m.add(1, 2))\n'
				.. 'local ok, err = pcall(m.boom)\nprint(ok, (string.find(tostring(err), "kaboom", 1, true)) ~= nil)\n'
				.. 'print("still running")',
			{ "--allow", "hello_native" }
		)
		spec.eq(res.code, 0, res)
		spec.eq(spec.lines(res.stdout), { "3", "false\ttrue", "still running" }, res)
	end)
end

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
	spec.test("require opens cargos own output through package cpath", { story = STORY, ac = 1, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		installCargoOutput(sandbox, libs)
		local res = sandbox:script(
			'package.cpath = "./target/release/lib?.dylib;./target/release/lib?.so;" .. package.cpath\n'
				.. 'local m = require("hello_native")\nprint(m.greet("neoc"), m.add(2, 3))',
			{ "--allow", "hello_native" }
		)
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "hello, neoc\t5", res)
	end)

	spec.test("require a dot b calls luaopen a b and a hyphen drops the prefix", { story = STORY, ac = 2, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		t.native_libs()
		local multi = t.multi_library()
		for _, rel in { "a/b", "a/v1-b/c" } do
			proc.copy(multi, `{sandbox.work}/{rel}.{EXT}`)
		end
		local res = sandbox:script('print(require("a.b"))\nprint(require("a.v1-b.c"))', { "--allow", "a.b,a.v1-b.c" })
		spec.eq(res.code, 0, res)
		spec.eq(spec.words(res.stdout), { "a_b", "b_c" }, res)
	end)

	spec.test("the all in one loader opens the roots library and asks for the whole name", { story = STORY, ac = 3, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		t.native_libs()
		local multi = t.multi_library()
		sandbox:putNative(multi, "a") -- ./a.<ext> holds luaopen_a_b; there is no a/b.<ext>
		sandbox:write("main.luau", 'print(require("a.b"))')
		local denied = sandbox:run({ "--allow", "a", "main.luau" }) -- the root's name is not the name asked for
		spec.ok(denied.code == 1 and spec.contains(denied.output, 'permission denied for module "a.b"'), denied)
		local r = sandbox:tty({ "run", "main.luau" }, { typed = { "o" } })
		spec.has(flat(r.prompt), "native module a.b", r)
		spec.ok(r.status == 0 and spec.contains(r.text, "a_b"), r)
		local ok = sandbox:run({ "--allow", "a.b", "main.luau" })
		spec.ok(ok.code == 0 and spec.trim(ok.stdout) == "a_b", ok)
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
			sandbox:write("main.luau", 'print(require("hello_native").add(1, 1))')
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
		sandbox:write("main.luau", 'print(require("hello_native").add(1, 1))')
		local r = sandbox:tty({ "run", "main.luau" }, { typed = { "a" } })
		spec.has(flat(r.prompt), `neoc wants to load native module hello_native (hello_native.{EXT})`, r)
		spec.eq(r.status, 0, r)
		spec.eq(spec.json.deserialize(sandbox:read("neoc.json")), { allow = { "hello_native" } })
		spec.eq(sandbox:run({ "main.luau" }).code, 0)
		-- a path as package.cpath names it keeps its folders: only the leading ./ goes
		installCargoOutput(sandbox, libs)
		sandbox:write("neoc.json", '{ "allow": [] }')
		sandbox:write("deep.luau", 'package.cpath = "./target/release/lib?.' .. EXT .. '"\nrequire("hello_native")')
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
		local req = sandbox:script('print(pcall(require, "ctor_lib"))', nil, { env = env })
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
			'local m = require("hello_native")\nprint(m.add(1, 2))\n'
				.. 'local ok, err = pcall(m.boom)\nprint(ok, (string.find(tostring(err), "kaboom", 1, true)) ~= nil)\n'
				.. 'print("still running")',
			{ "--allow", "hello_native" }
		)
		spec.eq(res.code, 0, res)
		spec.eq(spec.lines(res.stdout), { "3", "false\ttrue", "still running" }, res)
	end)
end

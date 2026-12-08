--!nocheck
-- Story 011: Refuse a native module built for another neoc.

local proc = require("../harness/proc")
local runner = require("../harness/runner")
local nat = require("../harness/native")

local STORY = { "neoc", "011" }
local flat = runner.flat
local STALE = "neoc-module/1 luau/1 mlua/0.0.0" -- what the stale-abi fixture exports

local function requireHello(sandbox: any, lib: string): any
	sandbox:putNative(lib)
	return sandbox:script('local ok, err = pcall(require, "./hello_native")\nprint(ok)\nprint(err)', { "--allow", "hello_native" })
end

return function(spec)
	spec.test("a library that exports the abi string is checked before its entry runs", { story = STORY, ac = 1, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local good = requireHello(sandbox, libs:good())
		spec.eq(spec.lines(good.stdout)[1], "true", good) -- same string as neoc's: loads
		local stale = requireHello(sandbox, libs:stale())
		spec.eq(spec.lines(stale.stdout)[1], "false") -- a different one never gets to be a module
		spec.has(stale.stdout, "hello_native")
	end)

	spec.test("a library with a different abi string is refused naming both strings", { story = STORY, ac = 2, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local ours = nat.abiString(libs:good())
		spec.matches(ours, "^neoc%-module/%d+ luau/%S+ mlua/%d+%.%d+%.%d+$")
		local out = flat(requireHello(sandbox, libs:stale()).stdout)
		spec.has(out, "built for `" .. STALE .. "`")
		spec.has(out, "this neoc is `" .. ours .. "`")
	end)

	spec.test("the error says to rebuild against the matching neoc module", { story = STORY, ac = 3, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local out = flat(requireHello(sandbox, libs:stale()).stdout)
		spec.has(out, "Rebuild it against the neoc-module crate that matches this neoc")
	end)

	spec.test("the error names the mlua version to pin", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local ours = nat.abiString(libs:good())
		local version = string.match(ours, "mlua/([^/]*)$")
		local out = flat(requireHello(sandbox, libs:stale()).stdout)
		spec.has(out, `mlua = "={version}"`)
	end)

	spec.test("a library without the abi export is not a neoc module", { story = STORY, ac = 5, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local out = flat(requireHello(sandbox, libs:noabi()).stdout)
		spec.startsWith(out, "false")
		spec.ok(spec.contains(out, "is not a neoc module") and spec.contains(out, "neoc_module_abi"), out)
	end)

	spec.test("a refused librarys entry never runs", { story = STORY, ac = 6, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		t.native_libs()
		proc.copy(t.ctor_library(), `{sandbox.work}/ctor_lib.{nat.ext()}`)
		local opened = sandbox.root .. "/opened"
		local res = sandbox:script('print(pcall(require, "./ctor_lib"))', { "--allow", "ctor_lib" }, { env = { NEOC_SPEC_MARK_OPEN = opened } })
		spec.has(res.flat, "is not a neoc module", res)
		spec.ok(not proc.exists(opened))
	end)

	spec.test("a refused librarys load time initialisers never run either", { story = STORY, ac = 6, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		t.native_libs()
		proc.copy(t.ctor_library(), `{sandbox.work}/ctor_lib.{nat.ext()}`)
		local mark = sandbox.root .. "/mark"
		sandbox:script('print(pcall(require, "./ctor_lib"))', { "--allow", "ctor_lib" }, { env = { NEOC_SPEC_MARK = mark } })
		spec.ok(not proc.exists(mark))
	end)

	spec.test("a library that cannot be opened names the file and the systems reason", { story = STORY, ac = 7, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		sandbox:write(`broken_lib.{nat.ext()}`, "this is not a shared library")
		local res = sandbox:script('print(pcall(require, "./broken_lib"))', { "--allow", "broken_lib" })
		local out = flat(res.stdout)
		spec.startsWith(out, "false", res)
		spec.has(out, `native module broken_lib (broken_lib.{nat.ext()}) cannot be opened:`)
		local reason = spec.trim(spec.split(out, "cannot be opened:")[2])
		spec.ok(#reason > 5, reason) -- dlopen's own words
	end)
end

--!nocheck
-- Story 009: Control where modules are found, the Lua way.

local proc = require("../harness/proc")

local STORY = { "neoc", "009" }

local DEFAULT_PATH = "./?.luau;./?.lua;./?/init.luau;./?/init.lua"
local DEFAULT_CPATH = "./?.so;./?.dylib"
local SHOW = "print(package.path)\nprint(package.cpath)"

--- Lua 5.1 leaves the ';' that was beside ';;' (`a;;` gives `a;<default>;`): compare without stray separators.
local function norm(paths: string): string
	return (string.gsub(string.gsub(paths, "^;+", ""), ";+$", ""))
end

local function show(spec: any, sandbox: any, env: any?): (string, string)
	local res = sandbox:script(SHOW, nil, { env = env })
	spec.eq(res.code, 0, res)
	local lines = spec.lines(res.stdout)
	return lines[1], lines[2]
end

return function(spec)
	spec.test("package path starts as lua path with double semicolon for the default and empty is empty", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		spec.eq((show(spec, sandbox, { LUA_PATH = "./mine/?.luau" })), "./mine/?.luau")
		spec.eq(norm((show(spec, sandbox, { LUA_PATH = "./mine/?.luau;;" }))), "./mine/?.luau;" .. DEFAULT_PATH)
		spec.eq(norm((show(spec, sandbox, { LUA_PATH = ";;./last/?.luau" }))), DEFAULT_PATH .. ";./last/?.luau")
		spec.eq((show(spec, sandbox, { LUA_PATH = "" })), "")
	end)

	spec.test("package cpath starts as lua cpath with double semicolon for the default", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		local _, c1 = show(spec, sandbox, { LUA_CPATH = "./native/?.so" })
		spec.eq(c1, "./native/?.so")
		local _, c2 = show(spec, sandbox, { LUA_CPATH = "./native/?.so;;" })
		spec.eq(norm(c2), "./native/?.so;" .. DEFAULT_CPATH)
	end)

	spec.test("with neither variable set the defaults apply", { story = STORY, ac = 3 }, function(t)
		local path, cpath = show(spec, t.sandbox())
		spec.eq(path, DEFAULT_PATH)
		spec.eq(cpath, DEFAULT_CPATH) -- the vault's default on Linux and macOS
	end)

	spec.test("assigning package path changes where the next require looks", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("elsewhere/m.luau", 'return "from elsewhere"')
		local res = sandbox:script(
			'print((pcall(require, "m")))\npackage.path = "./elsewhere/?.luau"\nprint(require("m"))\n'
				.. 'package.cpath = "./nowhere/?.so"\nprint(select(2, pcall(require, "z")))'
		)
		local lines = spec.lines(res.stdout)
		spec.ok(lines[1] == "false" and lines[2] == "from elsewhere", res)
		spec.ok(spec.contains(res.stdout, "no file './nowhere/z.so'") and not spec.contains(res.stdout, "no file './z.so'"), res)
	end)

	spec.test("lua path can point at a sibling folder and still find the scripts neighbours", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("text_utils/text_utils.luau", 'return { shout = function(s) return s:upper() .. "!" end }')
		sandbox:write("app/helper.luau", 'return "neighbour"')
		sandbox:write("app/main.luau", 'print(require("text_utils").shout("hi"), require("helper"))')
		local res = sandbox:run({ "main.luau" }, { cwd = sandbox.work .. "/app", env = { LUA_PATH = "../text_utils/?.luau;;" } })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "HI!\tneighbour", res)
	end)

	spec.test("package loaded preload loaders loadlib and seeall behave as in lua 51", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:script(
			[[
print(type(package.loaded), type(package.preload), type(package.loaders), type(package.loadlib), type(package.seeall))
print(#package.loaders)
for i, l in ipairs(package.loaders) do assert(type(l) == "function", i) end
-- preload: a function is the loader, called with the name; its value is stored in package.loaded
package.preload["made_up"] = function(name) return { name = name } end
print(require("made_up").name, package.loaded.made_up == require("made_up"))
-- the first loader is the preload loader: it answers a loader function for a preload entry, else an explanation
print(type(package.loaders[1]("made_up")), type(package.loaders[1]("absent_name")))
-- a loader inserted first is asked first
table.insert(package.loaders, 1, function(name) if name == "via_custom" then return function() return "custom!" end end end)
print(require("via_custom"))
-- seeall
local m = {}
package.seeall(m)
print(getmetatable(m).__index == _G)
-- loadlib on a missing file: nil, message, "open"
local f, msg, where = package.loadlib("./no_such_library.so", "*")
print(f, type(msg), where)
-- a value already in package.loaded is returned without any loader running
package.loaded.preset = "preset value"
print(require("preset"))
]],
			{ "-A" }
		)
		spec.eq(res.code, 0, res)
		local lines = spec.lines(res.stdout)
		spec.eq(lines[1], "table\ttable\ttable\tfunction\tfunction")
		spec.eq(lines[2], "4")
		spec.eq(lines[3], "made_up\ttrue")
		spec.eq(lines[4], "function\tstring")
		spec.eq(lines[5], "custom!")
		spec.eq(lines[6], "true")
		spec.startsWith(lines[7], "nil\tstring\topen")
		spec.eq(lines[8], "preset value")
	end)

	spec.test("neoc json and neoc environment variables do not change search paths", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write(
			"neoc.json",
			spec.json.serialize({
				allow = {},
				path = "./x/?.luau",
				cpath = "./x/?.so",
				package_path = "./x/?.luau",
				package = { path = "./x/?.luau" },
				luaPath = "./x/?.luau",
			})
		)
		local env = {
			NEOC_PATH = "./x/?.luau",
			NEOC_LUA_PATH = "./x/?.luau",
			NEOC_CPATH = "./x/?.so",
			NEOC_LUA_CPATH = "./x/?.so",
			NEOC_PACKAGE_PATH = "./x/?.luau",
			NEOC_MODULE_PATH = "./x/?.luau",
		}
		local path, cpath = show(spec, sandbox, env)
		spec.eq(path, DEFAULT_PATH)
		spec.eq(cpath, DEFAULT_CPATH)
	end)

	for _, kind in { "zip", "dir" } do
		spec.test(`in a package the extraction folder comes first on package cpath [{kind}]`, { story = STORY, ac = 8, tags = { "native" } }, function(t)
			local sandbox = t.sandbox()
			local libs = t.native_libs()
			local ext = string.match(libs:filename(), "%.([^.]+)$")
			local files = { ["main.luau"] = SHOW, [`hello_native.{ext}`] = proc.read(libs:good()) }
			local target
			if kind == "zip" then
				target = sandbox:makeZip("pkg.zip", files)
			else
				for name, data in files do
					sandbox:write("pkg/" .. name, data)
				end
				target = "pkg"
			end
			local res = sandbox:run({ target }, { env = { LUA_CPATH = "./mine/?.so" } })
			spec.eq(res.code, 0, res)
			local cpath = spec.lines(res.stdout)[2]
			local first, rest = string.match(cpath, "^([^;]*);?(.*)$")
			local native = sandbox.cache_dir .. "/native"
			spec.ok(spec.contains(first, native), cpath)
			spec.ok(string.sub(rest, 1, #"./mine/?.so") == "./mine/?.so" or spec.contains(rest, "./mine/?.so"), cpath)
			spec.ok(string.find(cpath, sandbox.cache_dir, 1, true) < string.find(cpath, "./mine/?.so", 1, true), cpath)
		end)
	end
end

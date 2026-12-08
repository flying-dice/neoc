--!nocheck
-- Story 015: Compile an app to one executable.

local proc = require("../harness/proc")
local native = require("../harness/native")

local STORY = { "neoc", "015" }

local APP = {
	["main.luau"] = 'local h = require("helper")\nprint(h, _NEOC_ARGS and table.concat(_NEOC_ARGS, ",") or "no-args")',
	["helper.luau"] = 'return "helped"',
}
local BARE_PATH = "/usr/bin:/bin" -- no cargo, no cargo's own folder

local function merge(base: any, more: any): any
	local out = table.clone(base)
	for k, v in more do
		out[k] = v
	end
	return out
end

--- Write an app into `<work>/<name>` and return its folder.
local function app(sandbox: any, name: string?, files: any?): string
	local n = name or "app"
	sandbox:writeAll(files or APP, n)
	return sandbox.work .. "/" .. n
end

--- Copy an executable into a folder with nothing else in it.
local function alone(sandbox: any, exe: string, name: string?): string
	local folder = sandbox.root .. "/nowhere"
	proc.mkdirp(folder)
	local dest = `{folder}/{name or "app-copy"}`
	proc.copy(exe, dest)
	proc.chmod("755", dest)
	return dest
end

local function dirOf(p: string): string
	return (string.match(p, "^(.*)/[^/]*$"))
end

local function sha256(file: string): string
	local r = proc.sh(`shasum -a 256 {proc.quote(file)} 2>/dev/null || sha256sum {proc.quote(file)}`)
	return string.match(r.stdout, "^(%x+)") :: string
end

return function(spec)
	spec.test("compile writes an executable named for the folder in it and prints built", { story = STORY, ac = 1 }, function(t)
		-- `neoc compile [dir] [--entry main.luau] [-o file]` writes an executable, by default named for the folder and placed in it, and prints `built <path>`: a copy of neoc with the app attached.
		local sandbox = t.sandbox()
		local folder = app(sandbox, "my-app")
		local res = sandbox:neoc({ "compile", folder })
		spec.eq(res.code, 0, res)
		local exe = folder .. "/my-app"
		spec.eq(spec.trim(res.stdout), "built " .. exe)
		spec.ok(proc.isFile(exe) and proc.run({ "test", "-x", exe }).code == 0)
		local run = sandbox:neoc({}, { exe = exe, cwd = sandbox.root })
		spec.ok(run.code == 0 and spec.trim(run.stdout) == "helped\tno-args", run)
	end)

	spec.test("compile takes entry and output and works from the current folder", { story = STORY, ac = 1 }, function(t)
		-- `neoc compile [dir] [--entry main.luau] [-o file]`...
		local sandbox = t.sandbox()
		local folder = app(sandbox, "proj", merge(APP, { ["other.luau"] = 'print("other entry")' }))
		local res = sandbox:neoc({ "compile", "--entry", "other.luau", "-o", folder .. "/prog" }, { cwd = folder }) -- no dir: the current folder
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "built " .. folder .. "/prog", res)
		spec.eq(spec.trim(sandbox:neoc({}, { exe = folder .. "/prog", cwd = sandbox.root }).stdout), "other entry")
	end)

	spec.test("the executable is a copy of neoc with the app attached", { story = STORY, ac = 1 }, function(t)
		-- ...a copy of neoc with the app attached.
		local sandbox = t.sandbox()
		local folder = app(sandbox)
		spec.eq(sandbox:neoc({ "compile", folder }).code, 0)
		local neocBytes = proc.read(sandbox.binary)
		local exeBytes = proc.read(folder .. "/app")
		spec.ok(#exeBytes > #neocBytes and string.sub(exeBytes, 1, #neocBytes) == neocBytes)
	end)

	spec.test("the app carries the entry the required files and the modules neoc json allows", { story = STORY, ac = 2 }, function(t)
		-- The app is the entry and every Luau file it requires, the modules `neoc.json` allows, and the native libraries among them.
		local sandbox = t.sandbox()
		local folder = app(sandbox, nil, {
			["main.luau"] = 'local h = require("lib.deep")\nrequire("@neoc/json")\nprint(h)\nlocal ok = pcall(require, "@neoc/fs")\nprint(ok)',
			["lib/deep.luau"] = 'return require("helper") .. "!"',
			["helper.luau"] = 'return "deep"',
			["neoc.json"] = '{ "allow": ["@neoc/json"] }',
		})
		spec.eq(sandbox:neoc({ "compile", folder }).code, 0)
		local exe = alone(sandbox, folder .. "/app")
		local res = sandbox:neoc({}, { exe = exe, cwd = dirOf(exe) })
		spec.eq(res.code, 0, res)
		spec.eq(spec.words(res.stdout), { "deep!", "false" }, res) -- @neoc/json carried, @neoc/fs not
	end)

	spec.test("a native library a relative require reaches is carried", { story = STORY, ac = 2, tags = { "native" } }, function(t)
		-- ...and the native libraries among them, each found where the app's literal `require` of a path or an alias reaches it.
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local folder = app(sandbox, nil, { ["main.luau"] = 'print(require("./hello_native").add(5, 6))', ["neoc.json"] = '{ "allow": ["hello_native"] }' })
		sandbox:putNative(libs:good(), nil, "app")
		spec.eq(sandbox:neoc({ "compile", folder }).code, 0)
		local exe = alone(sandbox, folder .. "/app") -- the library is not beside it
		local res = sandbox:neoc({}, { exe = exe, cwd = dirOf(exe) })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "11", res)
	end)

	spec.test("a granted library only a bare name requires is refused saying how to add the alias", { story = STORY, ac = 2, tags = { "native" } }, function(t)
		-- ...a granted library that no literal `require` of a path or an alias reaches is refused: there is no bare-name lookup.
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local folder = app(sandbox, nil, { ["main.luau"] = 'print(require("hello_native").add(5, 6))', ["neoc.json"] = '{ "allow": ["hello_native"] }' })
		sandbox:putNative(libs:good(), nil, "app")
		local res = sandbox:neoc({ "compile", folder }, { env = { LUA_CPATH = "./?.so;./?.dylib" } })
		spec.eq(res.code, 1, res)
		local err = res.flat_stderr
		spec.has(err, "native module `hello_native` is allowed in neoc.json, but no `require` of a path or an alias in the app reaches its library")
		spec.has(err, 'add { "aliases": { "hello_native": "./path/to/libhello_native" } } to the app\'s .luaurc and `require("@hello_native")`')
		spec.ok(not proc.exists(folder .. "/app"))
	end)

	spec.test("a native library not built yet names the places and says to build it", { story = STORY, ac = 3, tags = { "native" } }, function(t)
		-- A native library that is not built yet is an error that names the places looked and says to build it...
		local sandbox = t.sandbox()
		local folder = app(sandbox, nil, { ["main.luau"] = 'require("./hello_native")', ["neoc.json"] = '{ "allow": ["hello_native"] }' })
		local res = sandbox:neoc({ "compile", folder })
		spec.eq(res.code, 1, res)
		local err = res.flat_stderr
		spec.has(err, "native module `hello_native` is allowed in neoc.json but is not built")
		spec.has(err, `looked for hello_native.{native.ext()}`)
		spec.has(err, "cargo build --release")
	end)

	spec.test("a library built for another neoc is refused at compile", { story = STORY, ac = 3, tags = { "native" } }, function(t)
		-- ...one built for another neoc is refused as at run time.
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local folder = app(sandbox, nil, { ["main.luau"] = 'require("./hello_native")', ["neoc.json"] = '{ "allow": ["hello_native"] }' })
		sandbox:putNative(libs:stale(), nil, "app")
		local res = sandbox:neoc({ "compile", folder })
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "was built for `neoc-module/1 luau/1 mlua/0.0.0`"), res)
		spec.ok(not proc.exists(folder .. "/app"))
	end)

	spec.test("the executable runs with no neoc json target folder luau files or cargo", { story = STORY, ac = 4 }, function(t)
		-- The executable runs on a machine with no `neoc.json`, no `target/` folder, no Luau files and no cargo beside it.
		local sandbox = t.sandbox()
		local folder = app(sandbox, nil, merge(APP, { ["neoc.json"] = '{ "allow": ["@neoc/json"] }' }))
		sandbox:write("app/main.luau", 'require("@neoc/json")\nprint(require("helper"))')
		spec.eq(sandbox:neoc({ "compile", folder }).code, 0)
		local exe = alone(sandbox, folder .. "/app")
		local names = {}
		for _, e in proc.list(dirOf(exe)) do
			table.insert(names, e.name)
		end
		spec.eq(names, { string.match(exe, "[^/]*$") })
		local res = sandbox:neoc({}, { exe = exe, cwd = dirOf(exe), env = { PATH = BARE_PATH } })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "helped", res)
	end)

	spec.test("the executable needs no home when it carries no native library", { story = STORY, ac = 4 }, function(t)
		-- ...needs no files beside it (not even a home folder, when there is no library to extract).
		local sandbox = t.sandbox()
		local folder = app(sandbox)
		spec.eq(sandbox:neoc({ "compile", folder }).code, 0)
		local exe = alone(sandbox, folder .. "/app")
		local res = sandbox:neoc({}, { exe = exe, cwd = dirOf(exe), env = { HOME = false } })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "helped\tno-args", res)
	end)

	spec.test("at start the executable extracts its libraries and reaches each at its path in the app", { story = STORY, ac = 5, tags = { "native" } }, function(t)
		-- At start the executable extracts its native libraries to `~/.cache/neoc/native/<sha256>/`, reaches each at its path in the app...
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local folder = app(sandbox, nil, {
			["main.luau"] = 'print(require("./hello_native").add(1, 1))\nprint(package.cpath)',
			["neoc.json"] = '{ "allow": ["hello_native"] }',
		})
		sandbox:putNative(libs:good(), nil, "app")
		spec.eq(sandbox:neoc({ "compile", folder }).code, 0)
		local exe = alone(sandbox, folder .. "/app")
		local res = sandbox:neoc({}, { exe = exe, cwd = dirOf(exe) })
		spec.eq(res.code, 0, res)
		local extracted = `{sandbox.cache_dir}/native/{sha256(libs:good())}`
		local names = {}
		for _, e in proc.list(extracted) do
			table.insert(names, e.name)
		end
		spec.eq(names, { "hello_native." .. native.ext() })
		spec.eq(spec.lines(res.stdout), { "2", "nil" }, res) -- no search path: the library is reached at its path
	end)

	spec.test("the extracted libraries abi is checked at start", {
		story = STORY,
		ac = 5,
		tags = { "native" },
		skip = "needs an executable whose embedded library has a stale ABI string: patching the embedded library's ABI string invalidates its code signature and macOS kills the process when it is loaded (checked: SIGKILL), so the start-up check cannot be observed from outside; the compile-time refusal is covered by criterion 3",
	}, function(t)
		-- ...and checks their ABI.
	end)

	spec.test("compile runs no cargo and builds no library", { story = STORY, ac = 6 }, function(t)
		-- `neoc compile` runs no cargo and builds no library.
		local sandbox = t.sandbox()
		local fake = sandbox.root .. "/bin"
		local log = sandbox.root .. "/cargo-was-run"
		sandbox:write(fake .. "/cargo", `#!/bin/sh\necho "$@" >> "{log}"\nexit 1\n`, "755")
		spec.eq(sandbox:neoc({ "init", "p", "--kind", "app-rust" }).code, 0)
		local res = sandbox:neoc({ "compile", "p" }, { env = { PATH = `{fake}:{proc.getenv("PATH") or ""}` } })
		spec.eq(res.code, 1) -- the library is not built, and compile will not build it
		spec.ok(not proc.exists(log) and not proc.exists(sandbox.work .. "/p/rust/target"))
	end)

	spec.test("a missing entry stops the command naming the entry", { story = STORY, ac = 7 }, function(t)
		-- A missing entry stops the command with an error that names the entry (`--entry`).
		local sandbox = t.sandbox()
		local folder = app(sandbox)
		sandbox:write("empty/readme.txt", "x")
		local res = sandbox:neoc({ "compile", sandbox.work .. "/empty" })
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "main.luau: there is no script to run (--entry)"), res)
		res = sandbox:neoc({ "compile", folder, "--entry", "nothere.luau" })
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "nothere.luau: there is no script to run (--entry)"), res)
	end)

	spec.test("the executable is the neoc that built it so it runs where that neoc runs", { story = STORY, ac = 8 }, function(t)
		-- The executable is a copy of the neoc that built it, so it runs on the operating system and processor of that neoc, and its native libraries are those of that platform.
		local sandbox = t.sandbox()
		local folder = app(sandbox)
		spec.eq(sandbox:neoc({ "compile", folder }).code, 0)
		local neocBytes = proc.read(sandbox.binary)
		local exeBytes = proc.read(folder .. "/app")
		-- same executable format header (Mach-O / ELF magic, architecture) as the neoc that built it
		spec.ok(string.sub(exeBytes, 1, 64) == string.sub(neocBytes, 1, 64))
		spec.eq(sandbox:neoc({}, { exe = folder .. "/app", cwd = sandbox.root }).code, 0)
	end)
end

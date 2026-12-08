--!nocheck
-- Story 027: Know where neoc keeps what is mine.

local nat = require("../harness/native")
local proc = require("../harness/proc")
local target = require("../harness/target")

local STORY = { "neoc", "027" }

local function nativePackage(sandbox: any, libs: any, name: string?): string
	return sandbox:makeZip(name or "pkg.zip", {
		["main.luau"] = 'print(require("hello_native").add(1, 2))',
		["hello_native." .. nat.ext()] = proc.read(libs:good()),
	})
end

local function names(dir: string): { string }
	local out = {}
	for _, e in proc.list(dir) do
		table.insert(out, e.name)
	end
	return out
end

return function(spec)
	local trim = spec.trim

	-- Native libraries from packages and executables are kept at `$XDG_CACHE_HOME/neoc/native/<sha256>/`, else
	-- `~/.cache/neoc/native/<sha256>/`.
	for _, where in { "home", "xdg" } do
		spec.test(`native libraries are kept under the cache folder by hash [{where}]`, { story = STORY, ac = 1, tags = { "native" } }, function(t)
			local sandbox = t.sandbox()
			local libs = t.native_libs()
			local archive = nativePackage(sandbox, libs)
			local env = {}
			local base = sandbox.home .. "/.cache"
			if where == "xdg" then
				base = sandbox.root .. "/xdg"
				env = { XDG_CACHE_HOME = base }
			end
			local res = sandbox:run({ "--allow", "hello_native", archive }, { env = env })
			spec.ok(res.code == 0 and trim(res.stdout) == "3", res)
			local digest = proc.sha256(libs:good())
			spec.ok(proc.isFile(`{base}/neoc/native/{digest}/hello_native.{nat.ext()}`))
			-- an executable keeps its library in the same place
			sandbox:write("app/main.luau", 'print(require("hello_native").add(1, 1))')
			sandbox:write("app/neoc.json", '{ "allow": ["hello_native"] }')
			sandbox:putNative(libs:good(), nil, "app")
			spec.eq(sandbox:neoc({ "compile", "app" }).code, 0)
			local other = sandbox.root .. "/other-cache"
			local run = sandbox:neoc({}, { exe = sandbox.work .. "/app/app", cwd = sandbox.root, env = { XDG_CACHE_HOME = other } })
			spec.ok(run.code == 0 and proc.isDir(`{other}/neoc/native/{digest}`), run)
		end)
	end

	-- Trust answers for archives are kept at `$XDG_CONFIG_HOME/neoc/trust/<sha256>.json`, else
	-- `~/.config/neoc/trust/<sha256>.json`.
	for _, where in { "home", "xdg" } do
		spec.test(`trust answers are kept under the config folder by hash [{where}]`, { story = STORY, ac = 2 }, function(t)
			local sandbox = t.sandbox()
			local archive = sandbox:makeZip("app.zip", { ["main.luau"] = 'require("@neoc/fs")\nprint("RA" .. "N")' })
			local base = sandbox.home .. "/.config"
			local env = {}
			if where == "xdg" then
				base = sandbox.root .. "/xdgc"
				env = { XDG_CONFIG_HOME = base }
			end
			local r = sandbox:tty({ "run", archive }, { typed = { "a" }, env = env })
			spec.eq(r.status, 0, r)
			local digest = proc.sha256(archive)
			spec.ok(proc.isFile(`{base}/neoc/trust/{digest}.json`))
		end)
	end

	-- An XDG variable that is set but empty counts as not set.
	spec.test("an empty xdg variable counts as not set", { story = STORY, ac = 3, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local archive = nativePackage(sandbox, libs)
		local res = sandbox:run({ "--allow", "hello_native", archive }, { env = { XDG_CACHE_HOME = "" } })
		spec.ok(res.code == 0 and proc.isDir(sandbox.home .. "/.cache/neoc/native"), res)
		local trusted = sandbox:makeZip("t.zip", { ["main.luau"] = 'require("@neoc/fs")' })
		sandbox:tty({ "run", trusted }, { typed = { "a" }, env = { XDG_CONFIG_HOME = "" } })
		local found = false
		local trust = sandbox.home .. "/.config/neoc/trust"
		if proc.isDir(trust) then
			for _, n in names(trust) do
				if spec.endswith(n, ".json") then
					found = true
				end
			end
		end
		spec.ok(found, "no trust file under ~/.config/neoc/trust")
	end)

	-- With neither the XDG variable nor `HOME`, neoc stops with
	-- `cannot tell where to keep neoc's files: set HOME or <variable>`.
	spec.test("with neither the xdg variable nor home neoc stops saying what to set", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", { ["main.luau"] = 'print("RA" .. "N")' })
		local res = sandbox:run({ archive }, { env = { HOME = false } })
		spec.ok(res.code == 1 and not spec.contains(res.stdout, "RAN"), res)
		spec.has(res.flat_stderr, "cannot tell where to keep neoc's files: set HOME or XDG_CONFIG_HOME", res)
	end)

	-- ...`set HOME or <variable>` (the cache folder's variable for a compiled executable that carries a library).
	spec.test("the cache variable is named when the cache is what is needed", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		sandbox:writeAll({ ["main.luau"] = 'print(require("hello_native").add(1, 2))', ["neoc.json"] = '{ "allow": ["hello_native"] }' }, "app")
		sandbox:putNative(libs:good(), nil, "app")
		spec.eq(sandbox:neoc({ "compile", "app" }).code, 0)
		local res = sandbox:neoc({}, { exe = sandbox.work .. "/app/app", cwd = sandbox.root, env = { HOME = false } })
		spec.ok(res.code == 1 and spec.contains(res.flat_stderr, "set HOME or XDG_CACHE_HOME"), res)
	end)

	-- A library is written once per content hash and never overwritten, written beside its final name and renamed so that two
	-- runs at once never see half a file.
	spec.test("a library is written once per hash and never overwritten", { story = STORY, ac = 5, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local archive = nativePackage(sandbox, libs)
		spec.eq(sandbox:run({ "--allow", "hello_native", archive }).code, 0)
		local folder = sandbox.cache_dir .. "/native/" .. names(sandbox.cache_dir .. "/native")[1]
		local name = "hello_native." .. nat.ext()
		local file = folder .. "/" .. name
		local before = proc.mtime(file)
		local original = proc.read(file)
		spec.eq(sandbox:run({ "--allow", "hello_native", archive }).code, 0)
		spec.eq(proc.mtime(file), before) -- written once
		spec.eq(names(folder), { name }) -- no half-written leftovers beside it
		proc.write(file, "tampered") -- a file already there under the hash is never overwritten
		sandbox:run({ "--allow", "hello_native", archive })
		spec.eq(proc.read(file), "tampered")
		proc.write(file, original)
	end)

	-- ...renamed so that two runs at once never see half a file.
	spec.test("two runs at once never see half a file", { story = STORY, ac = 5, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		if target.isDocker() and proc.darwin then
			t:skip(
				"docker target on Docker Desktop for Mac: six containers sharing one bind-mounted cache do not see each other's "
					.. "renames atomically (the share's cache, not neoc); it runs on Linux hosts and in the local target"
			)
		end
		local archive = nativePackage(sandbox, libs)
		local procs = {}
		for i = 1, 6 do
			procs[i] = proc.spawn({ sandbox.neoc_bin, "run", "--allow", "hello_native", archive }, { cwd = sandbox.work, env = sandbox:env() })
			t:cleanup(function()
				if proc.alive(procs[i]) then
					proc.signal(procs[i], "KILL")
				end
			end)
		end
		local codes, outs = {}, {}
		for i, p in procs do
			codes[i] = proc.wait(p, 120)
			outs[i] = { proc.stdout(p), proc.stderr(p) }
		end
		spec.eq(codes, { 0, 0, 0, 0, 0, 0 }, spec.show(outs))
		for _, o in outs do
			spec.ok(trim(o[1]) == "3", spec.show(outs))
		end
	end)

	-- Deleting the cache is safe: libraries are extracted again at the next start.
	spec.test("deleting the cache is safe", { story = STORY, ac = 6, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local archive = nativePackage(sandbox, libs)
		spec.eq(sandbox:run({ "--allow", "hello_native", archive }).code, 0)
		proc.remove(sandbox.cache_dir)
		local res = sandbox:run({ "--allow", "hello_native", archive })
		spec.ok(res.code == 0 and trim(res.stdout) == "3" and proc.isDir(sandbox.cache_dir .. "/native"), res)
	end)

	-- Deleting a trust file is safe: the archive asks again.
	spec.test("deleting a trust file is safe and the archive asks again", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", { ["main.luau"] = 'require("@neoc/fs")\nprint("RA" .. "N")' })
		local first = sandbox:tty({ "run", archive }, { typed = { "a" } })
		spec.eq(first.status, 0, first)
		spec.eq(sandbox:run({ archive }).code, 0)
		for _, n in names(sandbox.trust_dir) do
			if spec.endswith(n, ".json") then
				proc.remove(sandbox.trust_dir .. "/" .. n)
			end
		end
		local again = sandbox:tty({ "run", archive }, { typed = { "n" } })
		spec.has(again.prompt, "neoc wants to load @neoc/fs", again)
	end)

	-- Apart from these two folders, neoc writes only what the person asked for: `neoc.json` on allow always, the files of
	-- `init`, the output of `bundle` and `compile`.
	spec.test("apart from those two folders neoc writes only what was asked", { story = STORY, ac = 7, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		sandbox:write("a.luau", 'require("@neoc/json")\nprint("a")')
		sandbox:write("neoc.json", '{ "allow": ["@neoc/json"] }')
		sandbox:write("main.luau", 'print("main")')
		local archive = nativePackage(sandbox, libs)
		local beforeWork, beforeHome = proc.tree(sandbox.work), proc.tree(sandbox.home)
		spec.eq(sandbox:run({ "a.luau" }).code, 0)
		spec.eq(sandbox:eval("print(1)").code, 0)
		spec.eq(sandbox:run({ "nothere.luau" }).code, 1) -- a failure writes nothing either
		spec.eq(sandbox:run({ "--allow", "hello_native", archive }).code, 0)
		local afterWork, afterHome = proc.tree(sandbox.work), proc.tree(sandbox.home)
		spec.eq(afterWork, beforeWork) -- nothing in the working directory
		local newHome = {}
		for _, p in afterHome do
			local old = false
			for _, q in beforeHome do
				if p == q then
					old = true
				end
			end
			if not old then
				table.insert(newHome, p)
			end
		end
		local only = #newHome > 0
		for _, p in newHome do
			if not (spec.startswith(p, ".cache") or spec.startswith(p, ".config")) then
				only = false
			end
		end
		spec.ok(only, spec.show(newHome)) -- only the two folders
		-- the commands that write say so: one output file each
		spec.eq(sandbox:neoc({ "bundle", "main.luau", "-o", "out.luau" }).code, 0)
		local added = {}
		for _, p in proc.tree(sandbox.work) do
			local old = false
			for _, q in beforeWork do
				if p == q then
					old = true
				end
			end
			if not old then
				table.insert(added, p)
			end
		end
		spec.eq(added, { "out.luau" })
		spec.eq(sandbox:neoc({ "init", "proj", "--kind", "app" }).code, 0)
	end)
end

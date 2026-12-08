--!nocheck
-- Story 007: Run an app from a folder, a zip or a tar.gz.

local proc = require("../harness/proc")
local runner = require("../harness/runner")

local STORY = { "neoc", "007" }
local flat = runner.flat

local MAIN = 'print("package ran")'

--- The *.json files of the trust store (sorted), none when it does not exist.
local function trustFiles(sandbox: any): { string }
	local out = {}
	if proc.isDir(sandbox.trust_dir) then
		for _, e in proc.list(sandbox.trust_dir) do
			if string.sub(e.name, -5) == ".json" then
				table.insert(out, e.name)
			end
		end
	end
	return out
end

local function big(megabytes: number): string
	return string.rep("0", megabytes * 1024 * 1024)
end

--- The files under `root` (not folders), relative paths.
local function filesUnder(root: string): { string }
	local out = {}
	if proc.isDir(root) then
		for _, rel in proc.tree(root) do
			if proc.isFile(`{root}/{rel}`) then
				table.insert(out, rel)
			end
		end
	end
	return out
end

local REQUEST = {
	["main.luau"] = 'require("@neoc/json")\nrequire("@neoc/time")\nprint("RA" .. "N")',
	["neoc.json"] = '{ "allow": ["@neoc/json", "@neoc/time"] }',
}

local function withExtra(files: { [string]: string }, extra: { [string]: string }): { [string]: string }
	local out = {}
	for k, v in files do
		out[k] = v
	end
	for k, v in extra do
		out[k] = v
	end
	return out
end

return function(spec)
	spec.test("run a folder runs main luau", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("pkg/main.luau", MAIN)
		local res = sandbox:run({ "pkg" })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "package ran", res)
	end)

	for _, key in { "main", "entry" } do
		spec.test(`run a folder runs the main or entry named in neoc json [{key}]`, { story = STORY, ac = 1 }, function(t)
			local sandbox = t.sandbox()
			sandbox:write("pkg/neoc.json", spec.json.serialize({ [key] = "start.luau" }))
			sandbox:write("pkg/start.luau", `print("started by {key}")`)
			sandbox:write("pkg/main.luau", 'print("wrong entry")')
			local res = sandbox:run({ "pkg" })
			spec.ok(res.code == 0 and spec.trim(res.stdout) == `started by {key}`, res)
		end)
	end

	for _, c in { { "app.zip", "zip" }, { "app.tar.gz", "targz" }, { "app.tgz", "targz" } } do
		for _, p in { { "", "at-root" }, { "app/", "under-one-folder" } } do
			spec.test(`archives run the same entry from root or one folder [{c[1]}-{p[2]}]`, { story = STORY, ac = 2 }, function(t)
				local sandbox = t.sandbox()
				local files = {
					["neoc.json"] = '{ "main": "start.luau" }',
					["start.luau"] = 'print(require("helper"))',
					["helper.luau"] = 'return "helped"',
				}
				if c[2] == "zip" then
					sandbox:makeZip(c[1], files, p[1])
				else
					sandbox:makeTargz(c[1], files, p[1])
				end
				local res = sandbox:run({ c[1] })
				spec.ok(res.code == 0 and spec.trim(res.stdout) == "helped", res)
			end)
		end
	end

	for _, kind in { "dir", "zip" } do
		spec.test(`inside a package require reads only the packages files [{kind}]`, { story = STORY, ac = 3 }, function(t)
			local sandbox = t.sandbox()
			local files = {
				["main.luau"] = 'print(require("lib.util"))\n'
					.. 'print("first", (pcall(require, "outside")))\n'
					.. `package.path = "{sandbox.work}/elsewhere/?.luau"\n`
					.. 'print("second", (pcall(require, "outside")))',
				["lib/util.luau"] = 'return "util from package root"',
			}
			sandbox:write("outside.luau", 'return "outside file"') -- beside the package: the working directory
			sandbox:write("elsewhere/outside.luau", 'return "outside file"')
			local target
			if kind == "dir" then
				sandbox:writeAll(files, "pkg")
				target = "pkg"
			else
				target = sandbox:makeZip("pkg.zip", files)
			end
			local res = sandbox:run({ target })
			spec.eq(res.code, 0, res)
			spec.eq(spec.lines(res.stdout), { "util from package root", "first\tfalse", "second\tfalse" }, res)
		end)
	end

	spec.test("a native library in a package is extracted to the cache and asks permission", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local libBytes = proc.read(libs:good())
		local name = "hello_native." .. string.match(libs:filename(), "%.([^.]+)$")
		local archive = sandbox:makeZip("pkg.zip", { ["main.luau"] = 'print(require("hello_native").add(20, 22))', [name] = libBytes })
		local r = sandbox:tty({ "run", archive }, { typed = { "o" } })
		spec.has(flat(r.prompt), "neoc wants to load native module hello_native", r)
		spec.ok(r.status == 0 and spec.contains(r.text, "42"), r)
		local cacheNative = sandbox.cache_dir .. "/native"
		local extracted = filesUnder(cacheNative)
		spec.eq(#extracted, 1, extracted)
		local folder, file = string.match(extracted[1], "^([^/]+)/([^/]+)$")
		spec.eq(file, name)
		spec.ok(#folder == 64 and string.match(folder, "^%x+$") ~= nil, folder) -- a sha-256 folder
		spec.ok(proc.read(`{cacheNative}/{extracted[1]}`) == libBytes)
		-- and under $XDG_CACHE_HOME when that is set
		local xdg = sandbox.root .. "/xdg-cache"
		local res = sandbox:run({ "--allow", "hello_native", archive }, { env = { XDG_CACHE_HOME = xdg } })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "42", res)
		local inXdg = filesUnder(xdg .. "/neoc/native")
		spec.eq(#inXdg, 1, inXdg)
		spec.eq(string.match(inXdg[1], "([^/]+)$"), name)
	end)

	spec.test("an unallowed native library in a package is refused without a terminal", { story = STORY, ac = 4, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local libs = t.native_libs()
		local name = "hello_native." .. string.match(libs:filename(), "%.([^.]+)$")
		local archive = sandbox:makeZip("pkg.zip", { ["main.luau"] = 'print(require("hello_native").add(1, 1))', [name] = proc.read(libs:good()) })
		local res = sandbox:run({ archive })
		spec.ok(res.code == 1 and spec.contains(res.output, "permission denied") and spec.contains(res.output, "hello_native"), res)
	end)

	for _, kind in { "zip", "dir" } do
		spec.test(`over 32 MiB of files is refused with the limit [{kind}]`, { story = STORY, ac = 5 }, function(t)
			local sandbox = t.sandbox()
			local target
			if kind == "zip" then
				target = sandbox:makeZip("big.zip", { ["main.luau"] = MAIN, ["blob.bin"] = big(33) }) -- a few KiB compressed
			else
				sandbox:write("big/main.luau", MAIN)
				sandbox:write("big/blob.luau", big(33))
				target = "big"
			end
			local res = sandbox:run({ target })
			spec.ok(res.code == 1 and spec.contains(res.flat, "32 MiB") and not spec.contains(res.stdout, "package ran"), res)
		end)
	end

	spec.test("over 32 MiB of any files in a folder is refused", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("big/main.luau", MAIN)
		sandbox:write("big/blob.bin", big(33))
		local res = sandbox:run({ "big" })
		spec.ok(res.code == 1 and spec.contains(res.flat, "32 MiB"), res)
	end)

	spec.test("an archive over 64 MiB is refused with the limit", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		local files = { { "main.luau", MAIN } }
		local blob = string.rep("0", 14 * 1024 * 1024) -- stored (the last argument), as pytest stored its random data
		for i = 0, 4 do
			table.insert(files, { `blob{i}.bin`, blob })
		end
		local path = sandbox:makeZip("huge.zip", files, nil, true)
		spec.ok(#proc.read(path) > 64 * 1024 * 1024)
		local res = sandbox:run({ path })
		spec.ok(res.code == 1 and spec.contains(res.flat, "64 MiB") and not spec.contains(res.stdout, "package ran"), res)
	end)

	for _, kind in { "zip", "dir" } do
		spec.test(`more than 2000 entries is refused with the limit [{kind}]`, { story = STORY, ac = 5 }, function(t)
			local sandbox = t.sandbox()
			local files = { ["main.luau"] = MAIN }
			for i = 0, 2000 do
				files[string.format("f%04d.txt", i)] = "x"
			end
			local target
			if kind == "zip" then
				target = sandbox:makeZip("many.zip", files)
			else
				sandbox:writeAll(files, "many")
				target = "many"
			end
			local res = sandbox:run({ target })
			spec.ok(res.code == 1 and spec.contains(res.output, "2000") and not spec.contains(res.stdout, "package ran"), res)
		end)
	end

	spec.test("a path over 240 characters is refused with the limit", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		local target = sandbox:makeZip("long.zip", { ["main.luau"] = MAIN, [string.rep("a", 241) .. ".luau"] = "x" })
		local res = sandbox:run({ target })
		spec.ok(res.code == 1 and spec.contains(res.output, "240") and not spec.contains(res.stdout, "package ran"), res)
	end)

	spec.test("hidden entries and node modules and macosx are skipped", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		local files = {
			["main.luau"] = 'for _, n in ipairs({"secret", "node_modules.dep", "__MACOSX.junk", "helper"}) do\n'
				.. "  print(n, (pcall(require, n)))\nend",
			[".secret.luau"] = "return 1",
			["secret.luau"] = "return 1",
			["node_modules/dep.luau"] = "return 1",
			["__MACOSX/junk.luau"] = "return 1",
			["helper.luau"] = "return 1",
		}
		-- a dot-file named like a module is not reachable as `.secret`; a visible neighbour is
		local res = sandbox:run({ sandbox:makeZip("a.zip", files) })
		spec.eq(res.code, 0, res)
		local seen = {}
		for _, line in spec.lines(res.stdout) do
			local parts = spec.split(line, "\t")
			seen[parts[1]] = parts[2]
		end
		spec.ok(seen["node_modules.dep"] == "false" and seen["__MACOSX.junk"] == "false" and seen["helper"] == "true", res)
		-- a hidden entry cannot be the entry either
		local onlyHidden = sandbox:run({ sandbox:makeZip("b.zip", { [".main.luau"] = MAIN, ["neoc.json"] = '{ "main": ".main.luau" }' }) })
		spec.ok(onlyHidden.code == 1 and not spec.contains(onlyHidden.stdout, "package ran"), onlyHidden)
	end)

	spec.test("links in an archive are skipped", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		-- the zip writer makes no links: tar does, from a scratch folder
		local src = t:tmp()
		proc.write(`{src}/main.luau`, 'print((pcall(require, "linked")))')
		local made = proc.run({ "/bin/sh", "-c", `ln -s {proc.quote(sandbox.work .. "/target.luau")} linked.luau && tar -czf {proc.quote(sandbox.work .. "/links.tar.gz")} main.luau linked.luau` }, { cwd = src })
		spec.eq(made.code, 0, made.stderr)
		sandbox:write("target.luau", "return 1")
		local res = sandbox:run({ sandbox.work .. "/links.tar.gz" })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "false", res)
	end)

	for _, bad in { "../evil.luau", "/abs.luau", "ok/../../evil.luau" } do
		spec.test(`an entry with an absolute path or dotdot refuses the whole package [{bad}]`, { story = STORY, ac = 6 }, function(t)
			local sandbox = t.sandbox()
			local path = sandbox:makeZip("bad.zip", { { "main.luau", MAIN }, { bad, "return 1" } })
			local res = sandbox:run({ path })
			spec.ok(res.code == 1 and not spec.contains(res.stdout, "package ran"), res)
			spec.has(res.squashed, bad)
		end)
	end

	spec.test("a packages allow list is one prompt listing the requested modules", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", REQUEST)
		local r = sandbox:tty({ "run", archive }, { typed = { "o" } })
		spec.ok(r.status == 0 and spec.contains(r.text, "RAN"), r)
		local p = flat(r.prompt)
		spec.ok(spec.contains(p, "asks to load these modules") and spec.contains(p, "@neoc/json") and spec.contains(p, "@neoc/time"), r)
		spec.eq(spec.count(r.prompt, "Allow?"), 1, r) -- one prompt, not one per module
		spec.eq(#trustFiles(sandbox), 0) -- allow once keeps nothing
	end)

	spec.test("the answer to a request is stored in the trust store keyed by the archives content", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", REQUEST)
		local r = sandbox:tty({ "run", archive }, { typed = { "a" } })
		spec.eq(r.status, 0, r)
		spec.ok(proc.exists(`{sandbox.trust_dir}/{proc.sha256(archive)}.json`))
		local again = sandbox:run({ archive }) -- no terminal, nothing asked
		spec.ok(again.code == 0 and spec.contains(again.stdout, "RAN"), again)
		local changed = sandbox:makeZip("app.zip", withExtra(REQUEST, { ["note.txt"] = "changed" }))
		local refused = sandbox:run({ changed })
		spec.ok(refused.code == 1 and not spec.contains(refused.stdout, "RAN"), refused)
	end)

	spec.test("a directory packages request answer is stored in the trust store", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		sandbox:writeAll(REQUEST, "pkg")
		local r = sandbox:tty({ "run", "pkg" }, { typed = { "a" } })
		spec.eq(r.status, 0, r)
		spec.eq(#trustFiles(sandbox), 1)
		local again = sandbox:run({ "pkg" })
		spec.ok(again.code == 0 and spec.contains(again.stdout, "RAN"), again)
	end)

	spec.test("without a terminal the request is refused before it runs", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", REQUEST)
		local res = sandbox:run({ archive })
		spec.ok(res.code == 1 and not spec.contains(res.stdout, "RAN"), res)
		-- squashed: the diagnostic wraps to the terminal's width, and a line may end inside a module name (`@neoc/` `json`)
		local stderr = runner.squash(res.stderr)
		spec.has(stderr, runner.squash("asks to load @neoc/json, @neoc/time, and there is nobody to ask"))
		spec.has(stderr, runner.squash("--allow @neoc/json,@neoc/time"))
		local ok = sandbox:run({ "--allow", "@neoc/json,@neoc/time", archive })
		spec.ok(ok.code == 0 and spec.contains(ok.stdout, "RAN"), ok)
	end)

	spec.test("the working directorys neoc json plays no part", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("neoc.json", '{ "allow": ["@neoc/fs"] }') -- the working directory allows @neoc/fs
		local archive = sandbox:makeZip("app.zip", { ["main.luau"] = 'require("@neoc/fs")\nprint("RA" .. "N")' })
		local res = sandbox:run({ archive })
		spec.ok(res.code == 1 and not spec.contains(res.stdout, "RAN") and spec.contains(res.output, "permission denied"), res)
	end)

	for _, kind in { "dir", "zip" } do
		spec.test(`a package with no entry says so and suggests main [{kind}]`, { story = STORY, ac = 8 }, function(t)
			local sandbox = t.sandbox()
			local files = { ["notes.txt"] = "nothing to run" }
			local target
			if kind == "dir" then
				sandbox:writeAll(files, "pkg")
				target = "pkg"
			else
				target = sandbox:makeZip("pkg.zip", files)
			end
			local res = sandbox:run({ target })
			spec.eq(res.code, 1, res)
			spec.has(res.flat_stderr, "there is no main.luau")
			spec.has(res.flat_stderr, 'set "main" in neoc.json')
		end)
	end

	for _, kind in { "dir", "zip" } do
		spec.test(`arguments after the package reach its script [{kind}]`, { story = STORY, ac = 9 }, function(t)
			local sandbox = t.sandbox()
			local files = { ["main.luau"] = 'print(table.concat(_NEOC_ARGS, "|"))' }
			local target
			if kind == "dir" then
				sandbox:writeAll(files, "pkg")
				target = "pkg"
			else
				target = sandbox:makeZip("pkg.zip", files)
			end
			local res = sandbox:run({ target, "one", "two", "--allow" })
			spec.ok(res.code == 0 and spec.trim(res.stdout) == "one|two|--allow", res)
			res = sandbox:run({ target, "--", "one" })
			spec.ok(res.code == 0 and spec.trim(res.stdout) == "--|one", res)
		end)
	end

	spec.test("a module allowed always at a prompt in a folder is not asked about again by the request", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("pkg/main.luau", 'require("@neoc/fs")\nprint("RA" .. "N")')
		local r = sandbox:tty({ "run", "pkg" }, { typed = { "a" } })
		spec.ok(r.status == 0 and spec.contains(r.text, "RAN"), r)
		spec.eq(spec.json.deserialize(sandbox:read("pkg/neoc.json")).allow, { "@neoc/fs" }) -- the folder's own request now names it
		local again = sandbox:tty({ "run", "pkg" }) -- at a terminal: no prompt for the request either
		spec.ok(again.status == 0 and spec.contains(again.text, "RAN") and not spec.contains(again.text, "Allow?"), again)
	end)

	spec.test("a folder with no library needs no home folder", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("pkg/main.luau", MAIN)
		local res = sandbox:run({ "pkg" }, { env = { HOME = false } })
		spec.ok(res.code == 0 and spec.trim(res.stdout) == "package ran", res)
	end)
end

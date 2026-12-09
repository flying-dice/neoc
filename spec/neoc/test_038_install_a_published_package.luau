--!nocheck
-- Alpha A2 (story 038, "install a published Luau package"): a published Loom package, with a transitive dependency, installed
-- by the pinned Lute's `lute pkg install` runs the same entry on Lute and on neoc.
--
-- The inputs are independent and public, nothing of this repository's:
--   FlipbookBatteries v0.9.0  https://github.com/flipbook-labs/flipbook-batteries  (commit ae6ffc6, loom.config.luau depends on Lute)
--   Lute v1.0.0               https://github.com/luau-lang/lute                    (commit a4fbce2, the transitive dependency)
-- The entry takes its value from the transitive package's installed file (`Packages/Lute@v1.0.0/batteries/base64.luau`,
-- aliased `lutepkg`, a name neither runtime carries, so neoc's own `@batteries` cannot stand in for it) beside one function of
-- the outer package (`@flipbook/src/find`). Three tests: the same output from two fresh installs, a changed value when the
-- transitive file is changed, and an error that names the import when the transitive package is absent.
--
-- The harness is POSIX (children run under /bin/sh), so on stock native Windows it stops before any case; Linux (WSL) runs it.
-- It needs the network (github.com, the archives `lute pkg install` fetches); SPEC_SKIP_NETWORK=1 skips it, saying so.

local proc = require("../harness/proc")

local STORY = { "neoc", "038" }

local LOOM = [[
return {
	package = {
		name = "a2app",
		version = "0.1.0",
		dependencies = {
			FlipbookBatteries = { rev = "v0.9.0", source = "https://github.com/flipbook-labs/flipbook-batteries", sourceKind = "github" },
		},
	},
}
]]

-- The entry, unchanged between runtimes, projects and tests. `find` is Flipbook's own; `base64` is Lute's, through the
-- transitive package.
local MAIN = [[
local find = require("@flipbook/src/find")
local base64 = require("@lutepkg/batteries/base64")
print("flipbook.find", #find("./data", "%.txt$"))
print("base64", buffer.tostring(base64.encode(buffer.fromstring("loom"))))
]]

local EXPECTED = "flipbook.find\t2\nbase64\tbG9vbQ==\n" -- base64 of "loom"
local GRANTS = "@lute/fs,@lute/process,@lute/system" -- what Flipbook's `@std/fs` and `@std/path` use

-- SHA-256 of four installed files: a change to any of these files' bytes is noticed. A retag that leaves their bytes
-- unchanged is not (the rest of each package is not hashed).
local DIGESTS = {
	["Packages/FlipbookBatteries@v0.9.0/init.luau"] = "def5b63137139b27584351c8f79431f860811510e957c96234e426411ecf00bf",
	["Packages/FlipbookBatteries@v0.9.0/src/find.luau"] = "24b00d4b8fa6d0d899678e3b29f09735bd0ca8ca3b78652d9a448e3a60afd50a",
	["Packages/FlipbookBatteries@v0.9.0/src/findWhere.luau"] = "a5bf78c03816d187fe8e01a68633fd2c4928e0b8e9d2eec848ae7b74b19da61c",
	["Packages/Lute@v1.0.0/batteries/base64.luau"] = "5692ad0af613d02d318a6f76b7267ef64f3972a769a068af7aa362e3c7cc0d1a",
}

local ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
local SWAPPED = "ABCDEFHGIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/" -- G and H exchanged

--- The pinned Lute's path (scripts/lute.sh fetches and checks it once, caching it under .tools).
local function luteBinary(): string
	local done = proc.run({ "/bin/sh", `{proc.repo}/scripts/lute.sh`, "--path" }, { timeout = 300 })
	assert(done.code == 0, "scripts/lute.sh --path failed:\n" .. done.stderr)
	local lute = string.match(done.stdout, "([^\n]+)%s*$")
	assert(lute ~= nil and proc.isFile(lute), "no pinned Lute: " .. done.stdout)
	return lute
end

--- A fresh project folder in the sandbox: its manifest, then `lute pkg install`, then the app's own `.luaurc`, written from
--- the lock `lute pkg install` generated (the app's names for the two installed folders), the entry and a folder to search.
local function project(spec: any, sandbox: any, name: string, lute: string): any
	sandbox:write(`{name}/loom.config.luau`, LOOM)
	local dir = sandbox:path(name)
	local done = proc.run({ lute, "pkg", "install" }, { cwd = dir, env = sandbox:env(), timeout = 180 })
	spec.ok(done.code == 0, `lute pkg install failed (it needs github.com; SPEC_SKIP_NETWORK=1 skips this test): {done.stderr}`)
	local lock = sandbox:read(`{name}/loom.lock.luau`)
	local installs = {}
	for installPath, package in string.gmatch(lock, 'installPath = "([^"]+)",%s*name = "([^"]+)"') do
		installs[package] = installPath
	end
	spec.ok(installs.FlipbookBatteries ~= nil and installs.Lute ~= nil, lock)
	sandbox:write(`{name}/.luaurc`, `\{ "aliases": \{ "flipbook": "./{installs.FlipbookBatteries}", "lutepkg": "./{installs.Lute}" \} \}\n`)
	sandbox:write(`{name}/main.luau`, MAIN)
	sandbox:write(`{name}/data/a.txt`)
	sandbox:write(`{name}/data/b.txt`)
	sandbox:write(`{name}/data/c.md`)
	return { name = name, dir = dir, lock = lock, installs = installs }
end

local function runLute(sandbox: any, lute: string, proj: any): any
	local done = proc.run({ lute, "run", "main.luau" }, { cwd = proj.dir, env = sandbox:env(), timeout = 60 })
	return { code = done.code, stdout = done.stdout, stderr = done.stderr, output = done.stdout .. done.stderr }
end

local function runNeoc(sandbox: any, proj: any): any
	return sandbox:run({ "--allow", GRANTS, "main.luau" }, { cwd = proj.dir })
end

local function skipOffline(t: any)
	if proc.getenv("SPEC_SKIP_NETWORK") == "1" then
		t:skip("SPEC_SKIP_NETWORK=1: the test installs published packages from github.com")
	end
end

return function(spec)
	-- The whole point of Alpha A2: a package someone else published, with a dependency of its own, installed the way a Lute
	-- user installs it, runs unchanged on neoc and gives Lute's output; a second clean project agrees.
	spec.test("a published package and its transitive dependency give the same value on lute and neoc in two fresh projects", { story = STORY, ac = { 1, 2 }, tags = { "network" } }, function(t)
		skipOffline(t)
		local sandbox = t.sandbox()
		local lute = luteBinary()
		local version = proc.run({ lute, "--version" })
		spec.eq(spec.trim(version.stdout), "1.0.0", version)

		local first = project(spec, sandbox, "first", lute)
		local second = project(spec, sandbox, "second", lute)
		for _, proj in { first, second } do
			-- the lock: Flipbook is the project's package, Lute only its dependency
			spec.has(proj.lock, 'packages = {"FlipbookBatteries@v0.9.0"}', proj.lock)
			spec.has(proj.lock, 'Lute = "Lute@v1.0.0"', proj.lock)
			spec.eq(proj.installs.Lute, "Packages/Lute@v1.0.0")
			spec.eq(proj.installs.FlipbookBatteries, "Packages/FlipbookBatteries@v0.9.0")
			for rel, digest in DIGESTS do
				spec.eq(proc.sha256(`{proj.dir}/{rel}`), digest, `{proj.name}/{rel}`)
			end
			-- the same entry bytes everywhere
			spec.eq(proc.sha256(`{proj.dir}/main.luau`), proc.sha256(`{first.dir}/main.luau`))
			local onLute, onNeoc = runLute(sandbox, lute, proj), runNeoc(sandbox, proj)
			spec.ok(onLute.code == 0 and onLute.stdout == EXPECTED, onLute)
			spec.ok(onNeoc.code == 0 and onNeoc.stdout == EXPECTED, onNeoc)
			spec.eq(onNeoc.stdout, onLute.stdout)
		end
		-- two independent installs produced the same lock
		spec.eq(first.lock, second.lock)
	end)

	-- The value must come from the installed file, not from something the runtime carries: change that file and the value
	-- changes on both runtimes.
	spec.test("the value comes from the installed transitive file, on lute and on neoc", { story = STORY, ac = 3, tags = { "network" } }, function(t)
		skipOffline(t)
		local sandbox = t.sandbox()
		local lute = luteBinary()
		local proj = project(spec, sandbox, "tampered", lute)
		local file = `{proj.dir}/Packages/Lute@v1.0.0/batteries/base64.luau`
		local source = proc.read(file)
		local from, to = string.find(source, ALPHABET, 1, true)
		spec.ok(from ~= nil, "the pinned base64.luau holds its alphabet")
		proc.write(file, string.sub(source, 1, from - 1) .. SWAPPED .. string.sub(source, to + 1))
		local expected = "flipbook.find\t2\nbase64\tbH9vbQ==\n"
		local onLute, onNeoc = runLute(sandbox, lute, proj), runNeoc(sandbox, proj)
		spec.ok(onLute.code == 0 and onLute.stdout == expected, onLute)
		spec.ok(onNeoc.code == 0 and onNeoc.stdout == expected, onNeoc)
	end)

	-- With the transitive package gone, neither runtime may find the import anywhere else, and the error names the import
	-- and the folder that is missing.
	spec.test("a missing transitive package fails both runtimes naming the import and the missing folder", { story = STORY, ac = 4, tags = { "network" } }, function(t)
		skipOffline(t)
		local sandbox = t.sandbox()
		local lute = luteBinary()
		local proj = project(spec, sandbox, "missing", lute)
		proc.remove(`{proj.dir}/Packages/Lute@v1.0.0`)
		spec.ok(proc.isDir(`{proj.dir}/Packages/FlipbookBatteries@v0.9.0`), "the outer package stays")
		local onLute, onNeoc = runLute(sandbox, lute, proj), runNeoc(sandbox, proj)
		for _, res in { { "lute", onLute }, { "neoc", onNeoc } } do
			local out = res[2]
			spec.ok(out.code ~= 0, res)
			spec.eq(out.stdout, "", res) -- neither value was printed
			spec.has(out.stderr, '@lutepkg/batteries/base64', res)
			spec.has(out.stderr, "Lute@v1.0.0", res)
		end
	end)
end

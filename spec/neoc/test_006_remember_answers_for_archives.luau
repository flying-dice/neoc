--!nocheck
-- Story 006: Remember answers for an archive I cannot modify.

local proc = require("../harness/proc")
local runner = require("../harness/runner")

local STORY = { "neoc", "006" }
local flat, squash = runner.flat, runner.squash

local APP = { ["main.luau"] = 'require("@neoc/fs")\nprint("RA" .. "N")' }

local function trustFile(sandbox: any, archive: string): string
	return `{sandbox.trust_dir}/{proc.sha256(archive)}.json`
end

--- Run the archive at a terminal and answer "allow always"; returns the terminal text and the status.
local function allowAlways(sandbox: any, archive: string, kw: any?): any
	local o = kw or {}
	return sandbox:tty({ "run", archive }, { typed = { "a" }, env = o.env })
end

return function(spec)
	for _, kind in { "zip", "targz" } do
		spec.test(`allow always for an archive is written to a trust file keyed by its sha256 [{kind}]`, { story = STORY, ac = 1 }, function(t)
			local sandbox = t.sandbox()
			local archive = if kind == "zip" then sandbox:makeZip("app.zip", APP) else sandbox:makeTargz("app.tar.gz", APP)
			local r = allowAlways(sandbox, archive)
			spec.ok(r.status == 0 and spec.contains(r.text, "RAN"), r)
			spec.eq(spec.json.deserialize(proc.read(trustFile(sandbox, archive))), { allow = { "@neoc/fs" } })
		end)
	end

	spec.test("the trust file lives under xdg config home when set", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", APP)
		local xdg = sandbox.root .. "/xdg-config"
		allowAlways(sandbox, archive, { env = { XDG_CONFIG_HOME = xdg } })
		spec.eq(spec.json.deserialize(proc.read(`{xdg}/neoc/trust/{proc.sha256(archive)}.json`)), { allow = { "@neoc/fs" } })
		spec.ok(not proc.exists(sandbox.trust_dir))
	end)

	spec.test("a later run of the same archive does not ask", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", APP)
		allowAlways(sandbox, archive)
		local res = sandbox:run({ archive }) -- no terminal: it can only run if the trust file allows it
		spec.ok(res.code == 0 and spec.contains(res.stdout, "RAN"), res)
		local r = sandbox:tty({ "run", archive }) -- at a terminal: no prompt either
		spec.ok(r.status == 0 and spec.contains(r.text, "RAN"), r)
	end)

	spec.test("a changed archive asks again", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", APP)
		allowAlways(sandbox, archive)
		local firstHash = proc.sha256(archive)
		local changed = sandbox:makeZip("app.zip", { ["main.luau"] = APP["main.luau"], ["extra.txt"] = "different content" })
		spec.ne(proc.sha256(changed), firstHash)
		local res = sandbox:run({ changed })
		spec.ok(res.code == 1 and spec.contains(res.output, "permission denied"), res)
		local r = sandbox:tty({ "run", changed }, { typed = { "n" } })
		spec.has(r.prompt, "neoc wants to load @neoc/fs", r)
	end)

	spec.test("the archive on disk is never modified", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", APP)
		local before = { proc.sha256(archive), proc.mtime(archive) }
		allowAlways(sandbox, archive)
		sandbox:run({ archive })
		spec.eq({ proc.sha256(archive), proc.mtime(archive) }, before)
	end)

	spec.test("the prompt names the trust file it will write", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", APP)
		local r = sandbox:tty({ "run", archive }, { typed = { "n" } })
		spec.has(flat(r.prompt), `(writes {trustFile(sandbox, archive)})`, r)
	end)

	spec.test("an invalid trust file stops the run naming it", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", APP)
		local target = trustFile(sandbox, archive)
		proc.write(target, "{ not json") -- makes the trust folder too
		local res = sandbox:run({ archive })
		spec.ok(res.code == 1 and spec.contains(res.squashed, squash(target)) and not spec.contains(res.stdout, "RAN"), res)
	end)

	spec.test("an archive run with no home and no xdg config home stops saying so", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		local archive = sandbox:makeZip("app.zip", { ["main.luau"] = 'print("RA" .. "N")' })
		local res = sandbox:run({ archive }, { env = { HOME = false } })
		spec.ok(res.code == 1 and not spec.contains(res.stdout, "RAN"), res)
		spec.has(res.flat_stderr, "cannot tell where to keep neoc's files")
	end)
end

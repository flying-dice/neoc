--!nocheck
-- Story 032: Every runtime API is typed in my editor.

local proc = require("../harness/proc")

local STORY = { "neoc", "032" }

return function(spec)
	spec.test("a project made with neoc pins the types package to that neoc's version", { story = STORY, ac = 3 }, function(t)
		-- A project gets them without hunting: they ship with each release, outside the runtime, as the `neoc-types` package at that release's tag; `neoc init` writes the dependency on it at its own version, with the `.luaurc` and luau-lsp settings that point at where `lute pkg install` puts it.
		local sandbox = t.sandbox()
		local res = sandbox:neoc({ "init", "proj", "--kind", "app" })
		spec.eq(res.code, 0, res)
		local loom = proc.read(sandbox.work .. "/proj/loom.config.luau")
		local rev = string.match(loom, 'rev = "([^"]+)"')
		spec.ok(rev ~= nil, loom)
		-- a release pins its tag; a development build pins the commit it was built from
		local version = sandbox:neoc({ "--version" })
		spec.eq(version.code, 0, version)
		local tag = string.match(version.stdout, "(%d+%.%d+%.%d+)")
		spec.ok(rev == `v{tag}` or string.match(rev, "^%x+$") ~= nil or rev == "main", { rev = rev, version = version.stdout })
		spec.has(proc.read(sandbox.work .. "/proj/.luaurc"), `Packages/neoc-types@{rev}/crates/neoc-vm/types/neoc`)
	end)
end

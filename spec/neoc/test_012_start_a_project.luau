--!nocheck
-- Story 012: Start a project of the right kind.

local proc = require("../harness/proc")

local STORY = { "neoc", "012" }

local FILES = {
	app = { "main.luau", "greet.luau", "greet.test.lua", "neoc.json", ".luaurc", ".vscode/settings.json", "loom.config.luau", "README.md" },
	["luau-lib"] = { "init.luau", ".gitattributes", ".gitignore", "my_lib.luau", "example.luau", "my_lib.test.lua", "neoc.json", ".luaurc", ".vscode/settings.json", "loom.config.luau", "README.md" },
	["rust-lib"] = { ".github/workflows/release.yml", "bench/kit.toml", "types/my_lib.d.luau", "Cargo.toml", "src/lib.rs", ".cargo/config.toml", ".gitignore", "neoc.json", ".luaurc", "example.luau", "README.md" },
	["app-rust"] = { "main.luau", "neoc.json", ".luaurc", ".cargo/config.toml", "README.md", "rust/Cargo.toml", "rust/src/lib.rs", "rust/.gitignore" },
}
local KINDS = { "app", "luau-lib", "rust-lib", "app-rust" }

local function sorted(list: { string }): { string }
	local out = table.clone(list)
	table.sort(out)
	return out
end

--- The files (not folders) under `root`, relative and sorted.
local function written(root: string): { string }
	local out = {}
	for _, rel in proc.tree(root) do
		if proc.isFile(`{root}/{rel}`) then
			table.insert(out, rel)
		end
	end
	return sorted(out)
end

return function(spec)
	spec.test("init app creates the files and the app runs", { story = STORY, ac = 1 }, function(t)
		-- `neoc init my-app --kind app` creates `main.luau`, `greet.luau`, `greet.test.lua`, `neoc.json` (`{ "allow": [] }`), `.luaurc` (strict) and `README.md` in `my-app`, and `neoc run main.luau` then runs.
		local sandbox = t.sandbox()
		local res = sandbox:neoc({ "init", "my-app", "--kind", "app" })
		spec.eq(res.code, 0, res)
		local root = sandbox.work .. "/my-app"
		spec.eq(written(root), sorted(FILES.app))
		spec.eq(spec.json.deserialize(proc.read(root .. "/neoc.json")), { allow = {} })
		spec.has(proc.read(root .. "/.luaurc"), "strict")
		local run = sandbox:run({ "main.luau" }, { cwd = root })
		spec.ok(run.code == 0 and spec.contains(run.stdout, "hello from my-app"), run)
	end)

	spec.test("the generated app test passes", { story = STORY, ac = 1 }, function(t)
		-- ...(the app's own `greet.test.lua`, run with `@neoc/test` allowed).
		local sandbox = t.sandbox()
		sandbox:neoc({ "init", "my-app", "--kind", "app" })
		local res = sandbox:run({ "--allow", "@neoc/test", "greet.test.lua" }, { cwd = sandbox.work .. "/my-app" })
		spec.ok(res.code == 0 and spec.contains(res.output, "1 passed"), res)
	end)

	spec.test("init luau-lib creates a module a test and an example that runs", { story = STORY, ac = 2 }, function(t)
		-- `--kind luau-lib` creates a module file named after the package, an `example.luau`, a test, `neoc.json` (allowing `@neoc/test` for the test), `.luaurc` and `README.md`, and `neoc run example.luau` runs.
		local sandbox = t.sandbox()
		local res = sandbox:neoc({ "init", "my-lib", "--kind", "luau-lib" })
		spec.eq(res.code, 0, res)
		local root = sandbox.work .. "/my-lib"
		spec.eq(written(root), sorted(FILES["luau-lib"]))
		spec.eq(spec.json.deserialize(proc.read(root .. "/neoc.json")), { allow = { "@neoc/test" } })
		local ex = sandbox:run({ "example.luau" }, { cwd = root })
		spec.eq(ex.code, 0, ex)
		local test = sandbox:run({ "my_lib.test.lua" }, { cwd = root }) -- @neoc/test comes from neoc.json: no flag
		spec.ok(test.code == 0 and spec.contains(test.output, "passed"), test)
	end)

	for _, c in {
		{ { "2" }, "luau-lib", "2" },
		{ { "luau-lib" }, "luau-lib", "luau-lib" },
		{ { "3" }, "rust-lib", "3-native" },
		{ { "rust-lib" }, "rust-lib", "rust-lib" },
		{ { "9", "nonsense", "", "1" }, "app", "9-nonsense-empty-1" },
		{ { "app" }, "app", "app" },
	} do
		spec.test(`without kind at a terminal it lists the four kinds and asks again on anything else [{c[3]}]`, { story = STORY, ac = 3 }, function(t)
			-- Without `--kind` at a terminal (stdin), neoc lists the four kinds and asks for a number or a name, asking again on anything else.
			local sandbox = t.sandbox()
			local r = sandbox:tty({ "init", "proj" }, { typed = c[1] })
			spec.has(r.prompt, "What do you want to make", r)
			spec.has(r.prompt, "a Luau package other scripts require", r)
			spec.has(r.prompt, "a native package built with Rust and Cargo", r)
			for _, name in KINDS do
				spec.has(r.prompt, name, r)
			end
			spec.eq(r.status, 0, r)
			spec.has(r.text, "wrote", r)
			local expect = {}
			for _, f in FILES[c[2]] do
				table.insert(expect, (spec.replace(f, "my_lib", "proj")))
			end
			spec.eq(written(sandbox.work .. "/proj"), sorted(expect))
		end)
	end

	spec.test("without kind and without a terminal it stops saying what to pass", { story = STORY, ac = 4 }, function(t)
		-- Without `--kind` and without a terminal, neoc stops with `say what to make with --kind app|luau-lib|rust-lib|app-rust`.
		local sandbox = t.sandbox()
		local res = sandbox:neoc({ "init", "fresh" })
		spec.eq(res.code, 1, res)
		spec.has(res.stderr, "say what to make with --kind app|luau-lib|rust-lib|app-rust")
		spec.ok(not sandbox:exists("fresh") or #written(sandbox.work .. "/fresh") == 0)
	end)

	spec.test("the name is the folders unless name says otherwise and dashes become underscores", { story = STORY, ac = 5 }, function(t)
		-- The name is the folder's unless `--name` says otherwise; a module's name is the name with `-` replaced by `_`.
		local sandbox = t.sandbox()
		spec.eq(sandbox:neoc({ "init", "fast-hash", "--kind", "luau-lib" }).code, 0)
		spec.ok(sandbox:exists("fast-hash/fast_hash.luau"))
		spec.eq(sandbox:neoc({ "init", "folder", "--kind", "luau-lib", "--name", "other-name" }).code, 0)
		spec.ok(sandbox:exists("folder/other_name.luau"))
		spec.eq(sandbox:neoc({ "init", "rustf", "--kind", "rust-lib", "--name", "my-mod" }).code, 0)
		local toml = sandbox:read("rustf/Cargo.toml")
		spec.has(toml, 'name = "my_mod"')
		spec.eq(sandbox:neoc({ "init", "appf", "--kind", "app", "--name", "shown" }).code, 0)
		spec.has(sandbox:run({ "main.luau" }, { cwd = sandbox.work .. "/appf" }).stdout, "hello from shown")
	end)

	local BAD_NAMES = {
		{ "", "empty" }, { "a b", "space" }, { "a.b", "dot" }, { "a/b", "slash" }, { "1abc", "digit-first" },
		{ "fn", "rust-keyword" }, { "struct", "rust-keyword-2" }, { "local", "luau-keyword" }, { "end", "luau-keyword-2" },
		{ "mlua", "crate-mlua" }, { "neoc_module", "crate-neoc-module" }, { "neoc-module", "crate-neoc-module-dash" },
		{ "std", "crate-std" }, { "core", "crate-core" }, { "alloc", "crate-alloc" },
	}
	for _, kind in { "luau-lib", "rust-lib", "app-rust" } do
		for _, b in BAD_NAMES do
			spec.test(`a bad module name is refused with a message [{kind}-{b[2]}]`, { story = STORY, ac = 6 }, function(t)
				-- For the kinds that have a module (every kind but `app`), a name that is empty, uses characters other than letters, digits, `_` and `-`, starts with a digit, is a keyword in Rust or Luau, or would collide with a crate (`mlua`, `neoc_module`, `std`, `core`, `alloc`) is refused with a message.
				local sandbox = t.sandbox()
				local res = sandbox:neoc({ "init", "proj", "--kind", kind, "--name", b[1] })
				spec.ok(res.code == 1 and spec.startswith(res.stderr, "error:"), res)
				spec.ok(not sandbox:exists("proj") or #written(sandbox.work .. "/proj") == 0)
			end)
		end
	end

	spec.test("the app kind checks no name because nothing is named after it", { story = STORY, ac = 6 }, function(t)
		-- (Status today: the `app` kind accepts any name, since nothing is named after it.)
		local sandbox = t.sandbox()
		local res = sandbox:neoc({ "init", "proj", "--kind", "app", "--name", "1 a b!" })
		spec.eq(res.code, 0, res)
	end)

	for _, kind in KINDS do
		spec.test(`init never overwrites a file [{kind}]`, { story = STORY, ac = 7 }, function(t)
			-- `neoc init` never overwrites a file: when any file it would write exists, it writes nothing and names the files.
			local sandbox = t.sandbox()
			spec.eq(sandbox:neoc({ "init", "proj", "--kind", kind, "--name", "proj" }).code, 0)
			local root = sandbox.work .. "/proj"
			local victim = root .. "/neoc.json"
			proc.write(victim, '{ "allow": ["mine"] }')
			proc.remove(root .. "/README.md") -- one of the files is missing, one is mine: nothing may be written, not even the missing one
			local res = sandbox:neoc({ "init", "proj", "--kind", kind, "--name", "proj" })
			spec.eq(res.code, 1, res)
			spec.ok(spec.contains(res.stderr, "already there, and not overwritten") and spec.contains(res.stderr, "neoc.json"))
			spec.eq(proc.read(victim), '{ "allow": ["mine"] }')
			spec.ok(not proc.exists(root .. "/README.md"))
		end)
	end

	spec.test("the directory is created when it does not exist", { story = STORY, ac = 8 }, function(t)
		-- The directory is created when it does not exist.
		local sandbox = t.sandbox()
		local res = sandbox:neoc({ "init", "deep/er/proj", "--kind", "app" })
		spec.ok(res.code == 0 and proc.isFile(sandbox.work .. "/deep/er/proj/main.luau"), res)
	end)

	for _, kind in KINDS do
		spec.test(`it prints how many files in which folder and lists them [{kind}]`, { story = STORY, ac = 9 }, function(t)
			-- When done it prints how many files it wrote, in which folder, and lists them.
			local sandbox = t.sandbox()
			local res = sandbox:neoc({ "init", "my-lib", "--kind", kind })
			spec.eq(res.code, 0, res)
			local lines = spec.lines(res.stdout)
			local count = #FILES[kind]
			spec.eq(lines[1], `wrote {count} files in my-lib:`)
			-- the list is the indented lines; the lines after it say how to install the type definitions and, from a
			-- development build's image, that the commit must be pushed (story 013): neither is a file
			local listed = {}
			for i = 2, #lines do
				if string.sub(lines[i], 1, 2) == "  " then
					table.insert(listed, spec.trim(lines[i]))
				end
			end
			spec.eq(#listed, count, res)
			spec.eq(sorted(listed), sorted(FILES[kind]))
		end)
	end

	for _, kind in { "app", "luau-lib" } do
		spec.test(`a luau project depends on the types package and points its editor at it [{kind}]`, { story = STORY, ac = 10 }, function(t)
			-- An `app` or a `luau-lib` also gets a `loom.config.luau` that depends on the `neoc-types` package at this neoc's version, a `.luaurc` aliasing `neoc` and `lute` into where `lute pkg install` puts it, and a `.vscode/settings.json` naming its `globals.d.luau`, the standard platform and the new solver; neoc says to run `lute pkg install`.
			local sandbox = t.sandbox()
			local res = sandbox:neoc({ "init", "proj", "--kind", kind })
			spec.eq(res.code, 0, res)
			local root = sandbox.work .. "/proj"
			local loom = proc.read(root .. "/loom.config.luau")
			spec.has(loom, 'name = "neoc-types"')
			spec.has(loom, 'source = "https://github.com/flying-dice/neoc"')
			spec.has(loom, 'sourceKind = "github"')
			local rev = string.match(loom, 'rev = "([^"]+)"')
			spec.ok(rev ~= nil and rev ~= "", loom)
			-- a release's types tag holds the definitions at its root; a development build's commit, in its tooling
			local types = if string.match(rev, "^types%-v")
				then `Packages/neoc-types@{rev}`
				else `Packages/neoc-types@{rev}/tooling/neoc-types/types`
			local rc = spec.json.deserialize(proc.read(root .. "/.luaurc"))
			spec.eq(rc.languageMode, "strict")
			spec.eq(rc.aliases, { neoc = `./{types}/neoc`, lute = `./{types}/lute` })
			local settings = spec.json.deserialize(proc.read(root .. "/.vscode/settings.json"))
			spec.eq(settings["luau-lsp.platform.type"], "standard")
			spec.eq(settings["luau-lsp.fflags.enableNewSolver"], true)
			spec.eq(settings["luau-lsp.types.definitionFiles"], { neoc = `{types}/globals.d.luau` })
			spec.has(res.stdout, "lute pkg install", res)
		end)
	end
end

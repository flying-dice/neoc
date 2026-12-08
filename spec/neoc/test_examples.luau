--!nocheck
-- The projects in examples/ do what their READMEs say, against the neoc under test.
--
-- Each test copies examples/ into its sandbox (so the docker target sees it) and runs the example there. The two Rust
-- examples are built with cargo once per session by the `example_libs` fixture (neoc never runs cargo), and the built
-- library is put where the example's `.luaurc` alias leads, cargo's own `target/release/`. NeoCloud's example
-- (neocloud-demo) is bundled here; deploying it is a NeoCloud test.

local nat = require("../harness/native")
local proc = require("../harness/proc")

local LUA_PATH = { LUA_PATH = "../text_utils/?.luau;;" } -- the library beside the app, by Lua's own LUA_PATH
local GREETING = 'hello from The Greeter App, Version Één: the-greeter-app-version-een (5 words, "The Greeter…")'

--- A copy of examples/ in the sandbox, without any build output.
local function examples(sandbox: any): string
	local copy = sandbox.work .. "/examples"
	proc.mkdirp(copy)
	local done = proc.sh(`cd {proc.quote(nat.EXAMPLES)} && tar --exclude=target -cf - . | (cd {proc.quote(copy)} && tar -xf -)`)
	assert(done.code == 0, "copying examples/ failed:\n" .. done.stderr)
	return copy
end

--- Put a built library where its example's `.luaurc` alias leads: cargo's default target/release/.
local function install(copy: string, exampleLibs: any, lib: string)
	local folder, crate
	for _, ex in nat.RUST_EXAMPLES do
		if ex[1] == lib then
			folder, crate = ex[2], ex[3]
		end
	end
	local built = exampleLibs[lib]
	local out = `{copy}/{folder}/{crate}/target/release`
	proc.mkdirp(out)
	proc.copy(built, `{out}/{string.match(built, "[^/]+$")}`)
end

return function(spec)
	local trim = spec.trim

	-- A file named `*.test.lua` ... that uses `@neoc/test` ends with `N passed`...
	spec.test("text utils test passes", { story = { "neoc", "023" }, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:run({ "text_utils.test.lua" }, { cwd = examples(sandbox) .. "/text_utils" })
		spec.ok(res.code == 0 and spec.contains(res.output, "3 passed"), res)
	end)

	-- With the default `package.path`, `require("greet")` loads `./greet.luau`...
	spec.test("text utils example requires its neighbour", { story = { "neoc", "008" }, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:run({ "example.luau" }, { cwd = examples(sandbox) .. "/text_utils" })
		spec.ok(res.code == 0 and trim(res.stdout) == "hello-world\tThe quick…\t4", res)
	end)

	-- `LUA_PATH="../text_utils/?.luau;;" neoc run main.luau` loads `text_utils` from the sibling folder and still finds the
	-- script's neighbours.
	spec.test("greeter app uses text utils through lua path", { story = { "neoc", "009" }, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		local app = examples(sandbox) .. "/greeter-app"
		local res = sandbox:run({ "main.luau" }, { cwd = app, env = LUA_PATH })
		spec.ok(res.code == 0 and trim(res.stdout) == GREETING, res)
		res = sandbox:run({ "--allow", "@neoc/test", "greet.test.lua" }, { cwd = app, env = LUA_PATH })
		spec.ok(res.code == 0 and spec.contains(res.output, "1 passed"), res)
	end)

	-- `neoc bundle main.luau -o app.luau` writes one `.luau` file ...; `neoc run app.luau` runs the bundle with no `LUA_PATH`
	-- and no neighbouring files.
	spec.test("greeter app bundles into one file that runs without lua path", { story = { "neoc", "014" }, ac = { 1, 2 } }, function(t)
		local sandbox = t.sandbox()
		local bundle = sandbox.root .. "/greeter.luau"
		local res = sandbox:neoc({ "bundle", "main.luau", "-o", bundle }, { cwd = examples(sandbox) .. "/greeter-app", env = LUA_PATH })
		spec.eq(res.code, 0, res)
		res = sandbox:run({ "--allow", "@neoc/unicode", bundle }, { cwd = sandbox.root })
		spec.ok(res.code == 0 and trim(res.stdout) == GREETING, res)
	end)

	-- `neoc bundle main.luau -o app.luau` writes one `.luau` file that holds the script and every Luau file it requires...
	spec.test("neocloud demo bundles text utils in through lua path", { story = { "neoc", "014" }, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		local bundle = sandbox.root .. "/neocloud-demo.luau"
		local res = sandbox:neoc({ "bundle", "main.luau", "-o", bundle }, { cwd = examples(sandbox) .. "/neocloud-demo", env = LUA_PATH })
		spec.ok(res.code == 0 and spec.contains(proc.read(bundle), "text_utils"), res)
	end)

	-- With `.luaurc` `{ "aliases": { "my_lib": "./target/release/libmy_lib" } }`, `require("@my_lib")` opens `libmy_lib`
	-- from cargo's own output folder; a native library is allowed by its bare name.
	spec.test("fast hash loads through its alias and is refused unless allowed", { story = { "neoc", "010" }, ac = { 1, 5 }, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local example_libs = t.example_libs()
		local copy = examples(sandbox)
		install(copy, example_libs, "fast_hash")
		local res = sandbox:run({ "example.luau" }, { cwd = copy .. "/fast_hash" }) -- its neoc.json allows it
		spec.ok(res.code == 0 and trim(res.stdout) == "9555e8555c62dcfd\t3\t0.1.0", res)
		local elsewhere = sandbox.root .. "/elsewhere" -- no neoc.json here or above it
		proc.mkdirp(elsewhere)
		proc.write(`{elsewhere}/.luaurc`, `\{ "aliases": \{ "fast_hash": "{copy}/fast_hash/target/release/libfast_hash" } }`)
		proc.write(`{elsewhere}/main.luau`, 'require("@fast_hash")')
		res = sandbox:run({ "--no-prompt", "main.luau" }, { cwd = elsewhere })
		spec.ok(res.code ~= 0 and spec.contains(res.flat_stderr, 'permission denied for module "fast_hash"'), res)
	end)

	-- The app is the entry and every Luau file it requires, the modules `neoc.json` allows, and the native libraries among
	-- them; the executable runs with no `neoc.json`, no `target/` folder, no Luau files and no cargo beside it.
	spec.test("hash tool runs and compiles to an executable that needs nothing beside it", { story = { "neoc", "015" }, ac = { 2, 4 }, tags = { "native" } }, function(t)
		local sandbox = t.sandbox()
		local example_libs = t.example_libs()
		local copy = examples(sandbox)
		install(copy, example_libs, "hash_tool")
		local sample = sandbox:write("sample.txt", "hash me\n")
		local line = `{proc.sha256(sample)}  {sample}`
		local res = sandbox:run({ "main.luau", sample }, { cwd = copy .. "/hash-tool" })
		spec.ok(res.code == 0 and trim(res.stdout) == line, res)
		local exe = sandbox.root .. "/hash-tool-exe"
		res = sandbox:neoc({ "compile", copy .. "/hash-tool", "-o", exe })
		spec.eq(res.code, 0, res)
		proc.remove(copy) -- nothing of the project is left
		res = sandbox:neoc({ sample }, { exe = exe, cwd = sandbox.root })
		spec.ok(res.code == 0 and trim(res.stdout) == line, res)
	end)
end

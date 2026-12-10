--!nocheck
-- Story 013: Build my native module with cargo and no surprises.

local proc = require("../harness/proc")
local runner = require("../harness/runner")
local native = require("../harness/native")
local target = require("../harness/target")

local STORY = { "neoc", "013" }

local RUST_LIB = { ".github/workflows/release.yml", "bench/kit.toml", "types/fast_hash.d.luau", "Cargo.toml", "src/lib.rs", ".cargo/config.toml", ".gitignore", "neoc.json", ".luaurc", "example.luau", "README.md" }
local APP_RUST = { "main.luau", "neoc.json", ".luaurc", ".cargo/config.toml", "README.md", "rust/Cargo.toml", "rust/src/lib.rs", "rust/.gitignore" }

local function sorted(list: { string }): { string }
	local out = table.clone(list)
	table.sort(out)
	return out
end

--- The files (not folders) under `root`, relative and sorted.
local function files(root: string): { string }
	local out = {}
	for _, rel in proc.tree(root) do
		if proc.isFile(`{root}/{rel}`) then
			table.insert(out, rel)
		end
	end
	return sorted(out)
end

local function init(spec: any, sandbox: any, kind: string, name: string?, where: string?): string
	local n = name or "fast-hash"
	local res = sandbox:neoc({ "init", where or n, "--kind", kind, "--name", n })
	spec.eq(res.code, 0, res)
	return where or `{sandbox.work}/{n}`
end

--- The first `name = "..."` line after the `[section]` header (as `^\[section\].*?^name = "([^"]+)"`).
local function nameIn(spec: any, toml: string, section: string): string?
	local seen = false
	for _, line in spec.split(toml, "\n") do
		if seen then
			local v = string.match(line, '^name = "([^"]+)"')
			if v then
				return v
			end
		elseif line == section or string.sub(line, 1, #section) == section then
			seen = true
		end
	end
	return nil
end

local function hasLine(spec: any, text: string, prefix: string): boolean
	for _, line in spec.split(text, "\n") do
		if string.sub(line, 1, #prefix) == prefix then
			return true
		end
	end
	return false
end

local function neocModuleLine(spec: any, toml: string): string
	for _, line in spec.split(toml, "\n") do
		if string.sub(line, 1, 11) == "neoc-module" then
			return line
		end
	end
	error("no neoc-module line in " .. toml)
end

local function startsWithAny(line: string, prefixes: { string }): boolean
	for _, p in prefixes do
		if string.sub(line, 1, #p) == p then
			return true
		end
	end
	return false
end

return function(spec)
	spec.test("init rust-lib writes the crate files", { story = STORY, ac = 1 }, function(t)
		-- `neoc init --kind rust-lib` writes `Cargo.toml`, `src/lib.rs`, `.cargo/config.toml`, `.gitignore`, `neoc.json`, `.luaurc`, `example.luau` and `README.md`. `.luaurc` names cargo's own output as the module's alias, and `example.luau` requires it as `require("@<name>")`.
		local sandbox = t.sandbox()
		local root = init(spec, sandbox, "rust-lib", "fast-hash")
		spec.eq(files(root), sorted(RUST_LIB))
		spec.eq(spec.json.deserialize(proc.read(root .. "/.luaurc")), { aliases = { fast_hash = "./target/release/libfast_hash" } })
		spec.has(proc.read(root .. "/example.luau"), 'require("@fast_hash")')
	end)

	spec.test("package lib and lua module name are one identifier and the crate type is cdylib", { story = STORY, ac = 2 }, function(t)
		-- In `Cargo.toml` the package name, the `[lib]` name and the Lua module name are one identifier, and the crate type is `cdylib`.
		local sandbox = t.sandbox()
		local root = init(spec, sandbox, "rust-lib", "fast-hash")
		local toml = proc.read(root .. "/Cargo.toml")
		local package = nameIn(spec, toml, "[package]")
		local lib = nameIn(spec, toml, "[lib]")
		spec.eq(package, "fast_hash")
		spec.eq(lib, "fast_hash")
		spec.ok(hasLine(spec, toml, 'crate-type = ["cdylib"]'), toml)
		local libRs = proc.read(root .. "/src/lib.rs")
		spec.has(libRs, `module!({lib}, api)`) -- what makes luaopen_<name>
		spec.eq(spec.json.deserialize(proc.read(root .. "/neoc.json")), { allow = { lib } })
		spec.has(proc.read(root .. "/example.luau"), `require("@{lib}")`)
		spec.has(proc.read(root .. "/.luaurc"), `"{lib}": "./target/release/lib{lib}"`)
	end)

	spec.test("neoc module is the one pin and brings mlua", { story = STORY, ac = 3 }, function(t)
		-- `neoc-module` is the crate's one NeoC dependency and brings exactly the mlua this neoc was built with: `Cargo.toml` has no `mlua` of its own, and its default `module` feature turns on `neoc-module/module` (mlua's module mode).
		local sandbox = t.sandbox()
		for _, c in { { "rust-lib", "Cargo.toml" }, { "app-rust", "rust/Cargo.toml" } } do
			local kind, manifest = c[1], c[2]
			local root = init(spec, sandbox, kind, "k-" .. string.gsub(kind, "%-", "_"))
			local toml = proc.read(`{root}/{manifest}`)
			local names = {}
			for _, l in spec.split(toml, "\n") do
				if string.match(l, "^[%w_%-]+ = ") and not startsWithAny(l, { "name", "version", "edition", "crate-type", "default", "module" }) then
					table.insert(names, (spec.split(l, " = ")[1]))
				end
			end
			spec.eq(names, { "neoc-module" }, toml)
			spec.ok(not hasLine(spec, toml, "mlua"), toml)
			spec.ok(spec.contains(toml, 'default = ["module"]') and spec.contains(toml, 'module = ["neoc-module/module"]'), toml)
		end
	end)

	spec.test("lib rs is an mlua ir module and module macro", { story = STORY, ac = 4 }, function(t)
		-- `src/lib.rs` declares the API as `#[mlua_ir::module("<name>")] mod api { ... }` and ends with `neoc_module::module!(<name>, api);`, the style of every module repository.
		local sandbox = t.sandbox()
		local text = proc.read(init(spec, sandbox, "rust-lib", "fast-hash") .. "/src/lib.rs")
		spec.ok(spec.contains(text, '#[mlua_ir::module("fast_hash")]') and spec.contains(text, "mod api {"))
		spec.endsWith(spec.trim(text), "neoc_module::module!(fast_hash, api);")
		spec.ok(not spec.contains(text, "lua_module") and not spec.contains(text, "abi!"))
	end)

	spec.test("cargo config passes undefined dynamic lookup on macos", { story = STORY, ac = 5 }, function(t)
		-- On macOS `.cargo/config.toml` passes `-undefined dynamic_lookup`, so `cargo build --release` links.
		local sandbox = t.sandbox()
		local config = proc.read(init(spec, sandbox, "rust-lib") .. "/.cargo/config.toml")
		spec.ok(spec.contains(config, 'cfg(target_os = "macos")') and spec.contains(config, "-undefined dynamic_lookup"))
	end)

	spec.test("a scaffolded crate builds with cargo build release and neoc runs it", { story = STORY, ac = 5, tags = { "cargo", "native" } }, function(t)
		-- ...so `cargo build --release` links (the test that drives cargo: scaffold, build, then `neoc run example.luau`).
		local sandbox = t.sandbox()
		if proc.getenv("SPEC_SKIP_CARGO") == "1" then
			t:skip("SPEC_SKIP_CARGO=1")
		end
		t.native_libs()
		if not native.supported() then
			t:skip("native modules are Linux and macOS only")
		end
		if target.isDocker() then
			t:skip("docker target: this builds the scaffolded crate with the host's cargo (offline, from its cache), which makes a host library the image's neoc cannot load; the local target runs it")
		end
		local root = init(spec, sandbox, "rust-lib", "fast-hash")
		-- outside a checkout the neoc-module dependency is a git dependency (no network here): point it at this checkout
		local manifest = root .. "/Cargo.toml"
		local out = {}
		for _, line in spec.split(proc.read(manifest), "\n") do
			if string.sub(line, 1, 14) == "neoc-module = " then
				line = `neoc-module = \{ path = "{runner.REPO}/crates/neoc-module" }`
			end
			table.insert(out, line)
		end
		proc.write(manifest, table.concat(out, "\n"))
		if proc.exists(runner.REPO .. "/rust-toolchain.toml") then
			proc.copy(runner.REPO .. "/rust-toolchain.toml", root .. "/rust-toolchain.toml")
		end
		local env = runner.hostEnv()
		env.CARGO_TARGET_DIR = sandbox.root .. "/cargo-target"
		env.RUSTFLAGS = nil -- it would replace .cargo/config.toml: one of the footguns the README names
		local done = proc.run({ "cargo", "build", "--release", "--offline" }, { cwd = root, env = env, timeout = 3600 })
		spec.eq(done.code, 0, string.sub(done.stdout .. done.stderr, -3000))
		-- .luaurc names ./target/release/libfast_hash as the alias: put cargo's output there, as a default target dir would
		local outDir = root .. "/target/release"
		proc.mkdirp(outDir)
		local name = "libfast_hash." .. native.ext()
		proc.copy(`{sandbox.root}/cargo-target/release/{name}`, `{outDir}/{name}`)
		local res = sandbox:run({ "example.luau" }, { cwd = root })
		spec.ok(res.code == 0 and spec.contains(res.stdout, "hello, world"), res)
	end)

	spec.test("the generated files name the footguns", { story = STORY, ac = 6 }, function(t)
		-- Comments in the generated files name the footguns: a mismatched name, `RUSTFLAGS` replacing the config, `panic = "abort"`, `unwrap` in a callback.
		local sandbox = t.sandbox()
		local root = init(spec, sandbox, "rust-lib")
		local toml = proc.read(root .. "/Cargo.toml")
		local libRs = proc.read(root .. "/src/lib.rs")
		local readme = proc.read(root .. "/README.md")
		spec.has(toml, "Keep the three in sync") -- the mismatched name
		spec.ok(spec.contains(toml, 'panic = "abort"') and spec.contains(toml, "Do NOT"))
		spec.has(libRs, "unwrap")
		spec.ok(spec.contains(readme, "RUSTFLAGS") and spec.contains(proc.read(root .. "/.cargo/config.toml"), "REPLACES"))
	end)

	spec.test("init app rust writes an app whose alias leads to rust target release and the crate in rust", { story = STORY, ac = 7 }, function(t)
		-- `--kind app-rust` writes a Luau app whose `.luaurc` names `./rust/target/release/lib<name>` as the module's alias, which `main.luau` requires as `require("@<name>")`, plus the library crate in `rust/`.
		local sandbox = t.sandbox()
		local root = init(spec, sandbox, "app-rust", "duo")
		spec.eq(files(root), sorted(APP_RUST))
		spec.eq(spec.json.deserialize(proc.read(root .. "/.luaurc")), { aliases = { duo = "./rust/target/release/libduo" } })
		local main = proc.read(root .. "/main.luau")
		spec.ok(spec.contains(main, 'require("@duo")') and not spec.contains(main, "package.cpath"), main)
		spec.has(proc.read(root .. "/rust/Cargo.toml"), 'name = "duo"')
	end)

	spec.test("local project commands leave the Cargo build and lockfile to the author", { story = STORY, ac = 8 }, function(t)
		-- No `neoc` command runs cargo, builds a library or edits a `Cargo.lock`.
		local sandbox = t.sandbox()
		local fake = sandbox.root .. "/bin"
		local log = sandbox.root .. "/cargo-was-run"
		sandbox:write(fake .. "/cargo", `#!/bin/sh\necho "$@" >> "{log}"\nexit 1\n`, "755")
		local env = { PATH = `{fake}:{proc.getenv("PATH") or ""}` }
		for _, kind in { "rust-lib", "app-rust" } do
			spec.eq(sandbox:neoc({ "init", "p-" .. string.gsub(kind, "%-", "_"), "--kind", kind }, { env = env }).code, 0)
		end
		local root = sandbox.work .. "/p-rust_lib"
		sandbox:write(root .. "/Cargo.lock", "# mine\n")
		sandbox:neoc({ "run", "example.luau" }, { cwd = root, env = env }) -- fails: the library is not built; it must not build it
		sandbox:neoc({ "compile" }, { cwd = root, env = env })
		sandbox:neoc({ "bundle", "example.luau", "-o", "out.luau" }, { cwd = root, env = env })
		spec.ok(not proc.exists(log), "cargo was run: " .. (if proc.exists(log) then proc.read(log) else ""))
		spec.ok(not proc.exists(root .. "/target"))
		spec.eq(proc.read(root .. "/Cargo.lock"), "# mine\n")
		spec.ok(not proc.exists(sandbox.work .. "/p-app_rust/rust/target") and not proc.exists(sandbox.work .. "/p-app_rust/rust/Cargo.lock"))
	end)

	for _, c in { { "rust-lib", "neoc.json" }, { "app-rust", "neoc.json" } } do
		spec.test(`neoc json of a rust kind allows the new module by name [{c[1]}]`, { story = STORY, ac = 9 }, function(t)
			-- `neoc.json` of a Rust kind allows the new module by name.
			local sandbox = t.sandbox()
			local root = init(spec, sandbox, c[1], "my-mod")
			spec.eq(spec.json.deserialize(proc.read(`{root}/{c[2]}`)), { allow = { "my_mod" } })
		end)
	end

	spec.test("neoc module dependency is a relative path inside a checkout", { story = STORY, ac = 10 }, function(t)
		-- The `neoc-module` dependency is a path relative to the crate when the project is made inside a checkout of this repository...
		local sandbox = t.sandbox()
		local checkout = t.checkout_dir()
		local root = checkout .. "/proj"
		local res = sandbox:neoc({ "init", root, "--kind", "rust-lib", "--name", "proj" })
		spec.eq(res.code, 0, res)
		local line = neocModuleLine(spec, proc.read(root .. "/Cargo.toml"))
		local rel = string.match(line, 'path = "([^"]+)"')
		spec.ok(rel ~= nil, line)
		spec.ok(string.sub(rel, 1, 1) ~= "/")
		spec.eq(proc.realpath(`{root}/{rel}`), proc.realpath(runner.REPO .. "/crates/neoc-module"))
	end)

	spec.test("neoc module dependency is a git revision elsewhere", { story = STORY, ac = 10 }, function(t)
		-- ...and otherwise a git dependency on the revision this neoc was built from.
		local sandbox = t.sandbox()
		local root = init(spec, sandbox, "rust-lib")
		local line = neocModuleLine(spec, proc.read(root .. "/Cargo.toml"))
		local rev = string.match(line, 'rev = "([0-9a-f]*)"')
		spec.ok(string.match(line, 'git = "https://[^"]+"') ~= nil and rev ~= nil and #rev == 40, line)
	end)
end

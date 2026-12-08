--!nocheck
-- Native-module fixtures, built with the person's own tools, as the vault says (neoc itself never runs cargo).

local process = require("@lute/process")
local proc = require("./proc")
local target = require("./target")
local dockerrun = require("./dockerrun")

local M = {}

local FIXTURE = proc.repo .. "/crates/neoc-module/tests/fixture"
M.FIXTURE = FIXTURE
M.LIB_NAME = "hello_native" -- require("hello_native") gives { greet(name), add(a, b) }

local function plain(text: string): string
	return (string.gsub(text, "%p", "%%%0"))
end

--- Docker target: the libraries are built in the builder image, for Linux, whatever the host is.
function M.supported(): boolean
	return target.isDocker() or proc.darwin or proc.linux
end

--- The library extension of the platform neoc runs on (docker target: Linux).
function M.ext(): string
	return if target.isDocker() or not proc.darwin then "so" else "dylib"
end

--- Docker target: run a shell script in the builder image (the neoc Dockerfile's native-test stage: toolchain and
--- sources), as the invoking user, with the temp root mounted at its own path. Cargo's home and target live under `root`.
function M.inBuilder(script: string, root: string, cwd: string?)
	local env = { HOME = "/tmp", CARGO_HOME = root .. "/cargo-home", CARGO_TARGET_DIR = root .. "/target" }
	local cmd = dockerrun.argv(target.nativeBuilderImage(), { "-c", script }, { mount = target.basetemp(), cwd = cwd or root, env = env, exe = "/bin/sh" })
	local done = proc.run(cmd, { timeout = 3600 })
	if done.code ~= 0 then
		error(`builder script failed:\n{script}\n{string.sub(done.stdout .. done.stderr, -3000)}`)
	end
end

function M.cc(): string?
	return proc.which("cc") or proc.which("clang") or proc.which("gcc")
end

function M.haveCc(): boolean
	return target.isDocker() or M.cc() ~= nil
end

--- Compile one C file into a shared library: with the host's compiler, or in the builder image (Linux).
function M.compileC(src: string, out: string, darwinFlags: { string })
	if target.isDocker() then
		M.inBuilder(`cc -shared -fPIC -o '{out}' '{src}'`, proc.join(src, ".."))
		return
	end
	local argv = { M.cc() :: string }
	for _, f in (if proc.darwin then darwinFlags else { "-shared", "-fPIC" }) do
		table.insert(argv, f)
	end
	table.insert(argv, "-o")
	table.insert(argv, out)
	table.insert(argv, src)
	local done = proc.run(argv)
	assert(done.code == 0, "cc failed:\n" .. done.stderr)
end

--- Run cargo, and say what it printed when it fails.
function M.runCargo(cmd: { string }, cwd: string, env: { [string]: string }?)
	local done = proc.run(cmd, { cwd = cwd, env = env, timeout = 3600 })
	if done.code ~= 0 then
		error(`{table.concat(cmd, " ")} failed in {cwd}:\n{string.sub(done.stdout .. done.stderr, -3000)}`)
	end
end

local EXAMPLES = proc.repo .. "/examples"
-- The Rust examples: library name -> { example folder, the crate's folder in it }.
local RUST_EXAMPLES = { { "fast_hash", "fast_hash", "." }, { "hash_tool", "hash-tool", "rust" } }
M.EXAMPLES = EXAMPLES
M.RUST_EXAMPLES = RUST_EXAMPLES

--- The Rust examples' libraries, built with `cargo build --release` as their READMEs say, from each example's folder
--- (cargo reads the macOS link setting in its .cargo/config.toml from there), into `root/target`: { library -> path }.
--- Docker target: in the builder image, for Linux.
function M.buildExamples(root: string): { [string]: string }
	local built = {}
	for _, ex in RUST_EXAMPLES do
		local lib, folder, crate = ex[1], ex[2], ex[3]
		local cmd = { "cargo", "build", "--release", "--manifest-path", `{crate}/Cargo.toml`, "--target-dir", root .. "/target" }
		if target.isDocker() then
			M.inBuilder(`cd /src/examples/{folder} && {table.concat(cmd, " ")}`, root)
		else
			local env = {}
			for k, v in process.env do
				if k ~= "RUSTFLAGS" then -- it would replace that config
					env[k] = v
				end
			end
			M.runCargo(cmd, `{EXAMPLES}/{folder}`, env)
		end
		built[lib] = `{root}/target/release/lib{lib}.{M.ext()}`
	end
	return built
end

--- Three builds of the fixture crate: one good, one with a stale ABI string, one with no `neoc_module_abi`.
local NativeLibs = {}
NativeLibs.__index = NativeLibs

function M.nativeLibs(root: string): any
	return setmetatable({ root = root, files = {} }, NativeLibs)
end

function NativeLibs:build(variant: string, features: string?): string
	local tdir = self.root .. "/target" -- one target dir: the dependencies (mlua) are built once, the crate per variant
	local cmd = { "cargo", "build", "--target-dir", tdir }
	if features then
		table.insert(cmd, "--features")
		table.insert(cmd, features)
	end
	if target.isDocker() then
		M.inBuilder(`cd /src/crates/neoc-module/tests/fixture && {table.concat(cmd, " ")}`, self.root)
	else
		M.runCargo(cmd, FIXTURE)
	end
	local name = `lib{M.LIB_NAME}.{M.ext()}`
	local lib = `{self.root}/{variant}/{name}`
	proc.mkdirp(`{self.root}/{variant}`)
	proc.copy(`{tdir}/debug/{name}`, lib)
	self.files[variant] = lib
	return lib
end

function NativeLibs:good(): string
	return self.files.good
end

function NativeLibs:stale(): string
	return self.files.stale
end

function NativeLibs:noabi(): string
	return self.files.noabi
end

function NativeLibs:filename(): string
	return `lib{M.LIB_NAME}.{M.ext()}`
end

--- A tiny C library with a load-time initialiser that touches the file named by $NEOC_SPEC_MARK (and its luaopen_ entry the
--- file named by $NEOC_SPEC_MARK_OPEN). It exports no `neoc_module_abi`, so neoc must refuse it (vault: story 011); whether
--- the initialiser ran first shows in whether the mark file appears. nil when there is no C compiler.
function M.buildCtorLibrary(root: string): string?
	if not M.haveCc() then
		return nil
	end
	local src = root .. "/ctor.c"
	proc.write(
		src,
		'#include <stdio.h>\n#include <stdlib.h>\n'
			.. '__attribute__((constructor)) static void init(void) {\n'
			.. '  const char *p = getenv("NEOC_SPEC_MARK");\n'
			.. '  if (p) { FILE *f = fopen(p, "w"); if (f) { fputs("ran", f); fclose(f); } }\n}\n'
			.. "int luaopen_ctor_lib(void *L) {\n"
			.. '  const char *p = getenv("NEOC_SPEC_MARK_OPEN");\n'
			.. '  if (p) { FILE *f = fopen(p, "w"); if (f) { fputs("ran", f); fclose(f); } }\n  return 0;\n}\n'
	)
	local out = `{root}/libctor_lib.{M.ext()}`
	M.compileC(src, out, { "-dynamiclib" })
	return out
end

--- The ABI string the running neoc expects, read from a library built for it (the fixture crate) or from the binary.
function M.abiString(file: string): string
	local r = proc.run({ "/bin/sh", "-c", `grep -a -o -E 'neoc-module/[0-9]+ luau/[^ ]+ mlua/[0-9]+\\.[0-9]+\\.[0-9]+' {proc.quote(file)} | head -n 1` }, { timeout = 300 })
	local abi = string.gsub(r.stdout, "%s+$", "")
	if abi == "" then
		error("no ABI string in " .. file)
	end
	return abi
end

--- A tiny C native module, right ABI string, with entries luaopen_a_b, luaopen_b_c, luaopen_a and luaopen_multi.
--- Each entry returns its own name as a string, so a test sees which entry neoc called. Copy it to any file name.
function M.buildMultiLibrary(root: string, abi: string): string?
	if not M.haveCc() then
		return nil
	end
	local src = root .. "/multi.c"
	proc.write(
		src,
		"typedef struct lua_State lua_State;\nextern void lua_pushstring(lua_State *, const char *);\n"
			.. `const char *neoc_module_abi(void) \{ return "{abi}"; }\n`
			.. "#define ENTRY(n) int luaopen_##n(lua_State *L) { lua_pushstring(L, #n); return 1; }\n"
			.. "ENTRY(a_b) ENTRY(b_c) ENTRY(a) ENTRY(multi)\n"
	)
	local out = `{root}/libmulti.{M.ext()}`
	M.compileC(src, out, { "-dynamiclib", "-undefined", "dynamic_lookup" })
	return out
end

--- The fixture crate with one more function, `boom()`, that panics: copied, patched and built in the shared target dir.
function M.buildPanicLibrary(libs: any): string
	local src = libs.root .. "/panic_src"
	proc.mkdirp(src)
	proc.run({ "/bin/sh", "-c", `cd {proc.quote(FIXTURE)} && tar --exclude=target -cf - . | (cd {proc.quote(src)} && tar -xf -)` })
	local toolchain = proc.repo .. "/rust-toolchain.toml" -- the copy lives outside the repo: keep the repo's compiler
	if proc.exists(toolchain) then
		proc.copy(toolchain, src .. "/rust-toolchain.toml")
	end
	local manifest = src .. "/Cargo.toml"
	local neocModule = if target.isDocker() then "/src/crates/neoc-module" else proc.repo .. "/crates/neoc-module"
	local text = string.gsub(proc.read(manifest), plain('path = "../.."'), function()
		return `path = "{neocModule}"`
	end)
	proc.write(manifest, text)
	local libRs = src .. "/src/lib.rs"
	local rs = proc.read(libRs)
	local old = "    Ok(exports)"
	local i, j = string.find(rs, old, 1, true)
	assert(i, "no `Ok(exports)` in the fixture's lib.rs")
	rs = string.sub(rs, 1, i - 1)
		.. '    exports.set("boom", lua.create_function(|_, ()| -> LuaResult<()> { panic!("kaboom") })?)?;\n    Ok(exports)'
		.. string.sub(rs, j + 1)
	proc.write(libRs, rs)
	local cmd = { "cargo", "build", "--target-dir", libs.root .. "/target" }
	if target.isDocker() then
		M.inBuilder(`cd '{src}' && {table.concat(cmd, " ")}`, libs.root)
	else
		M.runCargo(cmd, src)
	end
	local name = `lib{M.LIB_NAME}.{M.ext()}`
	proc.mkdirp(libs.root .. "/panic")
	local out = `{libs.root}/panic/{name}`
	proc.copy(`{libs.root}/target/debug/{name}`, out)
	return out
end

return M

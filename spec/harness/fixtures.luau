--!nocheck
-- The fixtures of the neoc suite (what `spec/conftest.py` gave under pytest). A test reads them off `t`:
--
--   t.sandbox()        a scratch HOME and working directory with a scrubbed environment (runner.Sandbox), one per test
--   t.neoc_bin         what a test runs as `neoc`: NEOC_BIN, or built once with `cargo build -p neoc`; with `--target docker`
--                      a script that runs the neoc image
--   t.neoc_binary      the real executable file (docker target: the binary copied out of the image)
--   t.native_libs      the native-module fixture crate built three ways (good, stale ABI, no ABI): `:good()`, `:stale()`,
--                      `:noabi()`, `:filename()`
--   t.ctor_library     a C library with a load-time initialiser (skips without a C compiler)
--   t.multi_library    a C native module with several luaopen_ entries (skips without a C compiler)
--   t.panic_library    the fixture crate with a `boom()` that panics
--   t.example_libs     the Rust examples' libraries, { library -> path }
--   t.neoc_abi         the ABI string reported by this neoc's module command
--   t.checkout_dir     a scratch folder inside this checkout (spec/.scratch/<test>), removed afterwards
--
-- Session fixtures are made on first use and shared by every test of the run.

local spec = require("./spec")
local proc = require("./proc")
local runner = require("./runner")
local target = require("./target")
local native = require("./native")
local dockerrun = require("./dockerrun")

local M = {}

local function sessionDir(name: string): string
	local dir = `{proc.scratch()}/session/{name}`
	proc.mkdirp(dir)
	return dir
end

local ready = spec.session(function()
	-- Docker target: remember the temp root (it is mounted into containers) and clear leftovers of killed runs.
	if target.isDocker() then
		target.setBasetemp(proc.scratch())
		target.sweepDeadProjects()
	end
	return true
end)

local neocBin = spec.session(function()
	ready()
	if proc.windows then
		error({ skip = "the neoc suite assumes a POSIX system (vault: Windows is open question 15)" }, 0)
	end
	if target.isDocker() then
		return dockerrun.writeWrapper(sessionDir("neoc-bin") .. "/neoc", target.image("neoc"), target.basetemp())
	end
	return runner.buildNeoc()
end)

local neocBinary = spec.session(function()
	local bin = neocBin()
	if target.isDocker() then
		return target.extractFromImage(target.image("neoc"), "/usr/local/bin/neoc", sessionDir("neoc-real") .. "/neoc")
	end
	return bin
end)

local function needNative(t: any)
	if not native.supported() then
		t:skip("dynamic native modules are supported on Linux and macOS only (vault decision 009)")
	end
end

local nativeLibs = spec.session(function()
	ready()
	local libs = native.nativeLibs(sessionDir("native"))
	libs:build("good", nil)
	libs:build("stale", "stale-abi")
	libs:build("noabi", "no-abi")
	return libs
end)

local ctorLibrary = spec.session(function()
	return native.buildCtorLibrary(sessionDir("ctor")) or false
end)

local neocAbi = spec.session(function()
	local result = proc.run({ neocBin(), "module", "abi" }, { cwd = sessionDir("neoc-abi") })
	assert(result.code == 0, result.stderr)
	return (string.gsub(result.stdout, "%s+$", ""))
end)

local multiLibrary = spec.session(function()
	return native.buildMultiLibrary(sessionDir("multi"), native.abiString(nativeLibs():good())) or false
end)

local panicLibrary = spec.session(function()
	return native.buildPanicLibrary(nativeLibs())
end)

local exampleLibs = spec.session(function()
	return native.buildExamples(sessionDir("examples"))
end)

spec.provide("neoc_bin", function()
	return neocBin()
end)
spec.provide("neoc_binary", function()
	neocBin()
	return neocBinary()
end)
spec.provide("sandbox", function(t)
	local bin = neocBin()
	local binary = neocBinary()
	return runner.sandbox(t:tmp(), bin, binary)
end)
spec.provide("native_libs", function(t)
	needNative(t)
	return nativeLibs()
end)
spec.provide("ctor_library", function(t)
	needNative(t)
	local lib = ctorLibrary()
	if not lib then
		t:skip("no C compiler (cc) to build a library with a load-time initialiser")
	end
	return lib
end)
spec.provide("multi_library", function(t)
	needNative(t)
	local lib = multiLibrary()
	if not lib then
		t:skip("no C compiler (cc) to build a library with several entry points")
	end
	return lib
end)
spec.provide("panic_library", function(t)
	needNative(t)
	return panicLibrary()
end)
spec.provide("example_libs", function(t)
	needNative(t)
	if proc.getenv("SPEC_SKIP_CARGO") == "1" then
		t:skip("SPEC_SKIP_CARGO=1")
	end
	return exampleLibs()
end)
spec.provide("neoc_abi", function()
	return neocAbi()
end)
spec.provide("checkout_dir", function(t)
	if target.isDocker() then
		t:skip("docker target: the scaffold is made by the image's neoc and a checkout is the host's; the local target covers it")
	end
	local base = proc.spec .. "/.scratch"
	local name = string.gsub(t.name, "%W", "_")
	local dir = `{base}/{name}`
	proc.remove(dir)
	proc.mkdirp(dir)
	t:cleanup(function()
		proc.remove(dir)
		pcall(function()
			if #proc.list(base) == 0 then
				proc.remove(base)
			end
		end)
	end)
	return dir
end)

--- Fixture-free access to the session fixtures for helpers that are not tests.
M.neocBin = neocBin
M.ready = ready

return M

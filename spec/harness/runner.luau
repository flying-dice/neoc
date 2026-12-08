--!nocheck
-- Black-box driver for the neoc binary: run it in a scratch directory, read its exit status and output.
--
-- Nothing here knows how neoc is written. It builds the binary (or takes NEOC_BIN), runs it in a sandbox with its own
-- HOME and a scrubbed environment, and hands back what a person or a CI log would see.

local process = require("@lute/process")
local proc = require("./proc")
local target = require("./target")
local dockerrun = require("./dockerrun")
local archive = require("./archive")

local M = {}

M.REPO = proc.repo

-- Environment variables that change how neoc finds files or modules: a test sets them on purpose or not at all.
local SCRUBBED = {
	HOME = true,
	XDG_CONFIG_HOME = true,
	XDG_CACHE_HOME = true,
	LUA_PATH = true,
	LUA_CPATH = true,
	NEOC_TEST_TIMEOUT_SECS = true,
	NO_COLOR = true,
	CLICOLOR_FORCE = true,
	RUST_BACKTRACE = true,
}

-- Docker Desktop for Mac shares host folders through a cache that serves a file rewritten stale for up to ~1.5 s.
local SETTLE_SECS = tonumber(process.env["SPEC_SETTLE_SECS"]) or (if proc.darwin then 1.6 else 0)

--- Collapse all whitespace (and the diagnostic frame's `│` bars): neoc wraps its lines to a width, so tests compare
--- words, not line breaks.
function M.flat(text: string): string
	text = string.gsub(text, "│", " ")
	local out = {}
	for w in string.gmatch(text, "%S+") do
		table.insert(out, w)
	end
	return table.concat(out, " ")
end

--- Drop all whitespace and diagnostic frame bars: for finding a long path that the error frame wrapped.
function M.squash(text: string): string
	text = string.gsub(text, "│", " ")
	return (string.gsub(text, "%s+", ""))
end

M.PROMPT_END = "›"

local Result = {}
Result.__index = Result
Result.__tostring = function(r)
	return string.format("Result(args=%s, rc=%d,\n stdout=%q,\n stderr=%q)", table.concat(r.args, " "), r.code, r.stdout, r.stderr)
end

--- What a run gave: `code` (the exit status; 128 + N when killed by signal N), `stdout`, `stderr`, and derived texts.
function M.result(args: { string }, code: number, stdout: string, stderr: string): any
	local r = setmetatable({ args = args, code = code, returncode = code, stdout = stdout, stderr = stderr }, Result)
	r.output = stdout .. stderr
	r.flat = M.flat(r.output)
	r.squashed = M.squash(r.output)
	r.flat_stderr = M.flat(stderr)
	return r
end

--- The neoc binary under test: NEOC_BIN, else `cargo build -p neoc` once and target/debug/neoc.
function M.buildNeoc(): string
	local given = process.env["NEOC_BIN"]
	if given and given ~= "" then
		local p = proc.abs(given)
		assert(proc.exists(p), `NEOC_BIN={given} does not exist`)
		return p
	end
	local built = proc.run({ "cargo", "build", "-p", "neoc" }, { cwd = proc.repo, timeout = 3600 })
	assert(built.code == 0, "cargo build -p neoc failed:\n" .. built.stderr)
	return M.targetDir() .. "/debug/neoc"
end

--- cargo's target directory (the workspace's).
function M.targetDir(): string
	local meta = proc.run({ "cargo", "metadata", "--format-version", "1", "--no-deps" }, { cwd = proc.repo, timeout = 300 })
	assert(meta.code == 0, meta.stderr)
	local json = require("@std/json")
	return json.deserialize(meta.stdout).target_directory
end

--- The environment of this process as a plain table.
function M.hostEnv(): { [string]: string }
	local out = {}
	for k, v in process.env do
		out[k] = v
	end
	return out
end

local Sandbox = {}
Sandbox.__index = Sandbox
M.Sandbox = Sandbox

--- A scratch world for one test: `home/` is HOME, `work/` is the working directory.
function M.sandbox(root: string, neocBin: string, binary: string?): any
	local self = setmetatable({}, Sandbox)
	self.root = root
	self.neoc_bin = neocBin -- what a test runs: the binary, or (docker target) a script that runs the image
	self.binary = binary or neocBin -- the real executable file (docker target: copied out of the image)
	self.home = root .. "/home"
	self.work = root .. "/work"
	proc.mkdirp(self.home)
	proc.mkdirp(self.work)
	self.config_dir = self.home .. "/.config/neoc"
	self.trust_dir = self.config_dir .. "/trust"
	self.cache_dir = self.home .. "/.cache/neoc"
	self._ran = false
	return self
end

-- -- environment --------------------------------------------------------------------------------------------------

--- The child's environment: this process's, scrubbed, HOME and TERM set, then `overrides` (a `false` value unsets).
function Sandbox:env(overrides: { [string]: any }?): { [string]: string }
	local env = {}
	for k, v in process.env do
		if not SCRUBBED[k] and string.sub(k, 1, 5) ~= "NEOC_" and string.sub(k, 1, 4) ~= "LUA_" then
			env[k] = v
		end
	end
	env.HOME = self.home
	env.TERM = "dumb"
	for k, v in overrides or {} do
		if v == false then
			env[k] = nil
		else
			env[k] = v
		end
	end
	return env
end

-- -- files --------------------------------------------------------------------------------------------------------

--- `rel` under the working directory, or itself when absolute.
function Sandbox:path(rel: string): string
	if string.sub(rel, 1, 1) == "/" then
		return rel
	end
	return self.work .. "/" .. rel
end

function Sandbox:write(rel: string, text: string?, mode: string?): string
	local p = self:path(rel)
	proc.write(p, text or "", mode)
	return p
end

function Sandbox:read(rel: string): string
	return proc.read(self:path(rel))
end

function Sandbox:exists(rel: string): boolean
	return proc.exists(self:path(rel))
end

function Sandbox:writeAll(files: { [string]: string }, base: string?)
	for rel, text in files do
		self:write(if base then base .. "/" .. rel else rel, text)
	end
end

--- A zip of `files` (a table name -> bytes, or a list of { name, bytes } to keep the order) at `rel`.
function Sandbox:makeZip(rel: string, files: any, prefix: string?, stored: boolean?): string
	local p = self:path(rel)
	proc.write(p, archive.zip(files, prefix or "", stored))
	return p
end

function Sandbox:makeTargz(rel: string, files: any, prefix: string?): string
	local p = self:path(rel)
	proc.write(p, archive.targz(files, prefix or ""))
	return p
end

--- Copy a built native library to `<folder>/<name>.<ext>`, where `require("./<name>")` from that folder reaches it.
function Sandbox:putNative(lib: string, name: string?, folder: string?): string
	local native = require("./native")
	local dest = proc.abs(self:path(`{folder or "."}/{name or "hello_native"}.{native.ext()}`))
	proc.mkdirp((string.match(dest, "^(.*)/[^/]*$")))
	proc.copy(lib, dest)
	return dest
end

-- -- running ------------------------------------------------------------------------------------------------------

--- Docker target: neoc, and any compiled executable made inside the temp root, run in the image; a host program
--- (`/bin/sh`) or the neoc_bin wrapper itself runs on the host.
function Sandbox:_inContainer(exe: string?): boolean
	if not target.isDocker() then
		return false
	end
	if exe == nil then
		return true
	end
	local real = proc.realpath(exe)
	local base = target.basetemp()
	return string.sub(real, 1, #base + 1) == base .. "/" and exe ~= self.neoc_bin
end

function Sandbox:_settle()
	if SETTLE_SECS > 0 and self._ran then
		proc.sleep(SETTLE_SECS)
	end
	self._ran = true
end

--- (argv, environment for the process we start). Docker target: `docker run ...` started with the real environment (it
--- needs its own HOME and DOCKER_*), the sandbox's variables passed in with -e and the unset ones with `env -u`.
function Sandbox:_command(args: { string }, exe: string?, cwd: string, env: { [string]: string }, overrides: { [string]: any }?, tty: boolean): ({ string }, { [string]: string })
	if not self:_inContainer(exe) then
		local argv = { exe or self.neoc_bin }
		for _, a in args do
			table.insert(argv, tostring(a))
		end
		return argv, env
	end
	self:_settle()
	local passed = dockerrun.forwarded(env)
	for k, v in overrides or {} do
		if v ~= false and env[k] ~= nil then
			passed[k] = env[k]
		end
	end
	local unset = {}
	for k, v in overrides or {} do
		if v == false then
			table.insert(unset, k)
		end
	end
	table.sort(unset)
	local entry = exe or "/usr/local/bin/neoc"
	local list = {}
	for _, a in args do
		table.insert(list, tostring(a))
	end
	if #unset > 0 then
		local real = entry
		entry = "/usr/bin/env"
		local pre = {}
		for _, k in unset do
			table.insert(pre, "-u")
			table.insert(pre, k)
			passed[k] = nil
		end
		table.insert(pre, real)
		for _, a in list do
			table.insert(pre, a)
		end
		list = pre
	end
	local cmd = dockerrun.argv(target.image("neoc"), list, { mount = target.basetemp(), cwd = cwd, env = passed, tty = tty, exe = entry })
	return cmd, M.hostEnv()
end

export type Kw = {
	cwd: string?,
	env: { [string]: any }?, -- overrides: a `false` value unsets the variable
	stdin: string?,
	timeout: number?,
	exe: string?,
	args: { string }?, -- script(): the script's own arguments
	name: string?, -- script(): the file name (default main.luau)
}

--- Run `neoc <args>` with no terminal: stdin is /dev/null unless `stdin` text is given.
function Sandbox:neoc(args: { string }, kw: Kw?): any
	local o = kw or {}
	local cwd = o.cwd or self.work
	local argv, penv = self:_command(args, o.exe, cwd, self:env(o.env), o.env, false)
	local done = proc.run(argv, { cwd = cwd, env = penv, stdin = o.stdin, timeout = o.timeout or 60 })
	return M.result(args, done.code, done.stdout, done.stderr)
end

function Sandbox:run(args: { string }, kw: Kw?): any
	local all = { "run" }
	for _, a in args do
		table.insert(all, a)
	end
	return self:neoc(all, kw)
end

function Sandbox:eval(source: string, args: { string }?, kw: Kw?): any
	local all = { "run", "-e", source }
	for _, a in args or {} do
		table.insert(all, a)
	end
	return self:neoc(all, kw)
end

--- Write `source` to a script and `neoc run` it: `neoc run <flags> <name> <args>`. neoc reads its own flags only before
--- the script; every argument after it is the script's (decision 037).
function Sandbox:script(source: string, flags: { string }?, kw: Kw?): any
	local o = kw or {}
	local name = o.name or "main.luau"
	self:write(name, source)
	local all = { "run" }
	for _, a in flags or {} do
		table.insert(all, a)
	end
	table.insert(all, name)
	for _, a in o.args or {} do
		table.insert(all, a)
	end
	return self:neoc(all, kw)
end

--- Run neoc under a pseudo-terminal (stdin, stdout and stderr are all a terminal). `kw.typed` is what a person types, a
--- line each (`false`: end of input, ^D), typed ahead a moment apart (see proc.tty); returns a Result whose `stdout` is
--- everything the terminal showed, `text` the same, and `prompt` what came before the first prompt mark.
function Sandbox:tty(args: { string }, kw: (Kw & { typed: { any }?, first: number?, gap: number? })?): any
	local o = kw or {}
	local cwd = o.cwd or self.work
	local argv, penv = self:_command(args, o.exe, cwd, self:env(o.env), o.env, true)
	local done = proc.tty(argv, { cwd = cwd, env = penv, typed = o.typed, first = o.first, gap = o.gap, timeout = o.timeout or 60 })
	local r = M.result(args, done.code, done.stdout, done.stderr)
	r.text = done.stdout
	local i = string.find(done.stdout, M.PROMPT_END, 1, true)
	r.prompt = if i then string.sub(done.stdout, 1, i - 1) else done.stdout
	r.status = done.code
	return r
end

return M

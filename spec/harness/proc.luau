--!nocheck
-- Processes and files for the executable specs (spec/README.md), on Lute v1.0.0's `@lute/process` and `@std/fs`.
--
-- Lute's `process.run` cannot close or feed stdin, scrub the environment (its `env` only adds), time out, signal or
-- start a background process, and it can lose the end of a large output or report a signalled child as exit 0. So every
-- child runs under a small `/bin/sh` script (the one seam): the environment is replaced with `env -i`, stdin comes from a
-- file, stdout and stderr go to files read after exit, a watchdog kills a child that outlives its timeout, and the exit
-- status is the shell's own, so a child killed by signal N is 128 + N and never 0.

local fs = require("@std/fs")
local path = require("@std/path")
local process = require("@lute/process")
local system = require("@lute/system")
local task = require("@lute/task")
local time = require("@lute/time")

local t0 = time.now()
local osReal = os
-- a monotonic wall clock for deadlines
local os = { clock = function() return time.since(t0) end, time = osReal.time }

local M = {}

local windows = string.lower(system.os) == "windows"
M.windows = windows

--- This repository's root and the spec folder, from the entry script (`spec/run.luau`).
M.spec = path.format(path.resolve(path.dirname(process.args[1])))
M.repo = path.format(path.resolve(M.spec, ".."))

local counter = 0
local scratchRoot: string? = nil

--- Where the processes' capture files live: set once by the runner (a temp folder removed at the end).
function M.scratch(): string
	if scratchRoot == nil then
		local base = process.env["TMPDIR"] or "/tmp"
		base = string.gsub(base, "/+$", "")
		local nonce = string.format("%d-%d", os.time(), math.floor(os.clock() * 1e6) % 1000000)
		local made = `{base}/w-spec-{nonce}`
		fs.createDirectory(made, { makeParents = true })
		-- the real path (macOS /var is /private/var): every path derived from it agrees with what a container mounts
		local r = process.run({ "/bin/sh", "-c", `cd {M.quote(made)} && pwd -P` })
		scratchRoot = if r.exitcode == 0 and r.stdout ~= "" then (string.gsub(r.stdout, "%s+$", "")) else made
	end
	return scratchRoot :: string
end

function M.finish()
	if scratchRoot ~= nil then
		pcall(fs.removeDirectory, scratchRoot, { recursive = true })
		scratchRoot = nil
	end
end

function M.getenv(name: string): string?
	return process.env[name]
end

--- This process's id (a child shell's parent).
function M.pid(): number
	return tonumber((string.gsub(process.run({ "/bin/sh", "-c", "echo $PPID" }).stdout, "%s+", ""))) :: number
end

function M.quote(text: string): string
	return "'" .. string.gsub(text, "'", "'\\''") .. "'"
end

local function quoteAll(argv: { string }): string
	local parts = {}
	for _, a in argv do
		table.insert(parts, M.quote(tostring(a)))
	end
	return table.concat(parts, " ")
end

local function nextName(): string
	counter += 1
	return `{M.scratch()}/p{counter}`
end

-- -- files --------------------------------------------------------------------------------------------------------

function M.exists(p: string): boolean
	return fs.exists(p)
end

function M.isDir(p: string): boolean
	return fs.exists(p) and fs.type(p) == "dir"
end

function M.isFile(p: string): boolean
	return fs.exists(p) and fs.type(p) == "file"
end

function M.mkdirp(p: string)
	fs.createDirectory(p, { makeParents = true })
end

function M.read(p: string): string
	return fs.readFileToString(p)
end

function M.write(p: string, text: string, mode: string?)
	M.mkdirp(path.format(path.dirname(p)))
	fs.writeStringToFile(p, text)
	if mode ~= nil then
		M.chmod(mode, p)
	end
end

--- `mode` as chmod takes it ("755", "555", "u+x").
function M.chmod(mode: string, p: string)
	process.run({ "chmod", mode, p })
end

function M.remove(p: string)
	process.run({ "rm", "-rf", p })
end

function M.copy(src: string, dest: string)
	M.mkdirp(path.format(path.dirname(dest)))
	process.run({ "cp", "-R", src, dest })
end

--- Directory entries (name, type), sorted by name.
function M.list(dir: string): { { name: string, type: string } }
	local out = {}
	for _, e in fs.listDirectory(dir) do
		table.insert(out, { name = e.name, type = e.type })
	end
	table.sort(out, function(a, b)
		return a.name < b.name
	end)
	return out
end

--- Every file and folder under `root`, as sorted paths relative to it (`rglob("*")`).
function M.tree(root: string): { string }
	local out = {}
	local function walk(dir: string, prefix: string)
		if not fs.exists(dir) then
			return
		end
		for _, e in M.list(dir) do
			local rel = prefix .. e.name
			table.insert(out, rel)
			if e.type == "dir" then
				walk(`{dir}/{e.name}`, rel .. "/")
			end
		end
	end
	walk(root, "")
	table.sort(out)
	return out
end

--- Files under `root` (relative paths), recursively, that end with `suffix`.
function M.find(root: string, suffix: string): { string }
	local out = {}
	for _, rel in M.tree(root) do
		if string.sub(rel, -#suffix) == suffix and M.isFile(`{root}/{rel}`) then
			table.insert(out, rel)
		end
	end
	return out
end

function M.join(...: string): string
	return path.format(path.join(...))
end

--- The folder that holds `p` (`join(p, "..")` would keep the `..`, and a folder made from it is `p` itself).
function M.dirname(p: string): string
	return path.format(path.dirname(p))
end

--- Absolute, normalised, symlinks not resolved.
function M.abs(p: string): string
	return path.format(path.resolve(p))
end

--- The real path (symlinks resolved), as `os.path.realpath`.
function M.realpath(p: string): string
	local r = process.run({ "/bin/sh", "-c", `cd {M.quote(p)} 2>/dev/null && pwd -P || (cd "$(dirname {M.quote(p)})" && echo "$(pwd -P)/$(basename {M.quote(p)})")` })
	return (string.gsub(r.stdout, "%s+$", ""))
end

function M.sleep(seconds: number)
	task.wait(seconds)
end

function M.now(): number
	return os.clock()
end

--- Seconds on a monotonic clock (fractional).
function M.clock(): number
	return os.clock()
end

--- The SHA-256 of a file's bytes, as 64 lowercase hex digits (`hashlib.sha256(bytes).hexdigest()`).
function M.sha256(p: string): string
	local r = process.run({ "/bin/sh", "-c", `(shasum -a 256 {M.quote(p)} || sha256sum {M.quote(p)}) 2>/dev/null` })
	local digest = string.match(r.stdout, "^(%x+)")
	assert(digest and #digest == 64, "cannot hash " .. p)
	return digest
end

--- A file's modification time with its sub-second part, as a string to compare (`st_mtime_ns`).
function M.mtime(p: string): string
	-- GNU first: GNU `stat -f` is the file system's status and succeeds, so it cannot be the probe (BSD has no `-c`)
	local r = process.run({ "/bin/sh", "-c", `stat -c %y {M.quote(p)} 2>/dev/null || stat -f %Fm {M.quote(p)}` })
	local stamp = string.gsub(r.stdout, "%s+$", "")
	-- two failed probes would compare equal and let a check pass without looking at the file
	assert(r.exitcode == 0 and stamp ~= "", `cannot read the modification time of {p}: {r.stderr}`)
	return stamp
end

function M.which(name: string): string?
	local r = process.run({ "/bin/sh", "-c", `command -v {M.quote(name)}` })
	if r.exitcode == 0 then
		local p = string.gsub(r.stdout, "%s+$", "")
		return p ~= "" and p or nil
	end
	return nil
end

-- -- running ------------------------------------------------------------------------------------------------------

export type Opts = {
	cwd: string?,
	env: { [string]: string }?, -- the child's whole environment; omitted: this process's
	stdin: string?, -- text for the child's stdin; omitted: /dev/null
	newGroup: boolean?, -- spawn(): its own process group, so a signal to this run's group does not reach it
	timeout: number?, -- seconds (default 60); a child still running then is killed and the call raises
}

export type Done = { code: number, stdout: string, stderr: string }

local function envPrefix(env: { [string]: string }?): string
	if env == nil then
		return ""
	end
	local parts = { "env -i" }
	local keys = {}
	for k in env do
		table.insert(keys, k)
	end
	table.sort(keys)
	for _, k in keys do
		table.insert(parts, M.quote(`{k}={env[k]}`))
	end
	return table.concat(parts, " ") .. " "
end

--- Run `argv` to completion and return its status and output.
function M.run(argv: { string }, opts: Opts?): Done
	local o = opts or {}
	local base = nextName()
	local timeout = o.timeout or 60
	local stdinPath = "/dev/null"
	if o.stdin ~= nil then
		stdinPath = base .. ".in"
		fs.writeStringToFile(stdinPath, o.stdin)
	end
	local script = table.concat({
		if o.cwd then `cd {M.quote(o.cwd)} || exit 126;` else "",
		`{envPrefix(o.env)}{quoteAll(argv)} <{M.quote(stdinPath)} >{M.quote(base .. ".out")} 2>{M.quote(base .. ".err")} &`,
		"c=$!;",
		-- the watchdog's own `sleep` is killed with it (the TERM trap), so none is left behind to outlive the command
		`( trap 'kill $sp 2>/dev/null; exit 0' TERM; sleep {timeout} & sp=$!; wait $sp; kill -9 $c 2>/dev/null; echo timeout > {M.quote(base .. ".to")} ) >/dev/null 2>&1 </dev/null & w=$!;`,
		"wait $c; rc=$?; kill $w 2>/dev/null; wait $w 2>/dev/null; exit $rc",
	}, " ")
	local r = process.run({ "/bin/sh", "-c", script })
	local code = r.exitcode
	if r.signal ~= nil and code == 0 then
		code = 129
	end
	local function slurp(p: string): string
		if fs.exists(p) then
			return fs.readFileToString(p)
		end
		return ""
	end
	local out, err = slurp(base .. ".out"), slurp(base .. ".err")
	local timedOut = fs.exists(base .. ".to")
	for _, ext in { ".in", ".out", ".err", ".to" } do
		pcall(fs.remove, base .. ext)
	end
	if timedOut then
		error(`timed out after {timeout}s: {quoteAll(argv)}\nstdout: {out}\nstderr: {err}`, 2)
	end
	return { code = code, stdout = out, stderr = err }
end

--- A shell command line (`/bin/sh -c`), same options.
function M.sh(script: string, opts: Opts?): Done
	return M.run({ "/bin/sh", "-c", script }, opts)
end

export type Background = { pid: number, base: string }

--- Start `argv` in the background (stdin /dev/null, stdout and stderr to files): returns its handle.
function M.spawn(argv: { string }, opts: Opts?): Background
	local o = opts or {}
	local base = nextName()
	local script = table.concat({
		if o.newGroup then "set -m;" else "", -- job control: the background job gets a process group of its own
		"(",
		if o.cwd then `cd {M.quote(o.cwd)} || exit 126;` else "",
		"trap : TERM INT HUP;",
		`{envPrefix(o.env)}{quoteAll(argv)} </dev/null >{M.quote(base .. ".out")} 2>{M.quote(base .. ".err")} &`,
		`cp=$!; echo $cp > {M.quote(base .. ".pid")};`,
		`wait $cp; echo $? > {M.quote(base .. ".rc")}`,
		") >/dev/null 2>&1 </dev/null &",
	}, " ")
	process.run({ "/bin/sh", "-c", script })
	local deadline = os.clock() + 10
	while not fs.exists(base .. ".pid") and os.clock() < deadline do
		task.wait(0.02)
	end
	task.wait(0.05)
	local pid = tonumber((string.gsub(M.read(base .. ".pid"), "%s+", "")))
	return { pid = pid :: number, base = base }
end

function M.alive(bg: Background): boolean
	return not fs.exists(bg.base .. ".rc")
end

--- Send a signal ("TERM", "KILL", "INT", "HUP", "USR1"...) to the background process.
function M.signal(bg: Background, name: string)
	process.run({ "/bin/sh", "-c", `kill -{name} {bg.pid} 2>/dev/null` })
end

--- Wait for the background process to exit; its status (128 + signal when signalled), or nil on timeout.
function M.wait(bg: Background, timeout: number?): number?
	local deadline = os.clock() + (timeout or 30)
	while os.clock() < deadline do
		if fs.exists(bg.base .. ".rc") then
			return tonumber((string.gsub(M.read(bg.base .. ".rc"), "%s+", "")))
		end
		task.wait(0.05)
	end
	return nil
end

--- What the background process wrote to stderr / stdout so far.
function M.stderr(bg: Background): string
	return if fs.exists(bg.base .. ".err") then fs.readFileToString(bg.base .. ".err") else ""
end

function M.stdout(bg: Background): string
	return if fs.exists(bg.base .. ".out") then fs.readFileToString(bg.base .. ".out") else ""
end

--- Poll `probe` until it returns something truthy (returned) or `timeout` seconds pass (nil); `probe` errors are misses.
function M.until_(probe: () -> any, timeout: number?, every: number?): any
	local deadline = os.clock() + (timeout or 15)
	local step = every or 0.2
	while os.clock() < deadline do
		local ok, value = pcall(probe)
		if ok and value then
			return value
		end
		task.wait(step)
	end
	return nil
end

-- -- a terminal ---------------------------------------------------------------------------------------------------

local isDarwin = string.lower(system.os) == "darwin"
M.darwin = isDarwin
M.linux = (not windows) and not isDarwin

export type Typed = string | false -- a line to type, or false for end-of-input (^D)

export type TtyOpts = {
	cwd: string?,
	env: { [string]: string }?,
	typed: { Typed }?, -- typed in order, one per `gap` seconds, the first after `first` seconds
	first: number?,
	gap: number?,
	timeout: number?,
}

--- Run `argv` with a pseudo-terminal as its stdin, stdout and stderr (`script`): what the person sees comes back as one
--- text (CRLF line ends, as a terminal sends them) with the exit status. Lute cannot read a terminal while writing to it,
--- so there is no expect-style conversation: what a test would answer is typed ahead, line by line, a moment apart; the
--- prompt text in front of the first prompt mark is `before`.
function M.tty(argv: { string }, opts: TtyOpts?): Done
	local o = opts or {}
	local feed = { "sleep " .. tostring(o.first or 1.0) }
	local gap = o.gap or 0.6
	for i, line in o.typed or {} do
		if i > 1 then
			table.insert(feed, "sleep " .. tostring(gap))
		end
		if line == false then
			table.insert(feed, "printf '\\004'")
		else
			table.insert(feed, `printf '%s\\n' {M.quote(line :: string)}`)
		end
	end
	table.insert(feed, "sleep 0.3")
	local inner = quoteAll(argv)
	local scriptCmd
	if isDarwin then
		scriptCmd = `script -q /dev/null {inner}`
	else
		scriptCmd = `script -qefc {M.quote(inner)} /dev/null`
	end
	local line = `( {table.concat(feed, "; ")} ) | {envPrefix(o.env)}{scriptCmd}`
	-- `pipefail` is not POSIX: the status is the last stage's (script's), which is the child's
	return M.run({ "/bin/sh", "-c", line }, { cwd = o.cwd, timeout = o.timeout or 60 })
end

return M

-- Small helpers the repository's Luau tooling shares (story 030, "Repository tooling is Luau"): run a program, write to
-- stderr, read and write files, walk folders, exit. Runs on the pinned Lute (scripts/lute.sh) and on neoc.
--
-- Lute v1.0.0 has no stderr writer, so `eprint` hands the text to a child shell in its environment (nothing is quoted);
-- and it exits 0 when the main thread raises after it has yielded, so `guard` runs a script's main under `xpcall` and
-- exits 1 itself.

local fs = require("@std/fs")
local process = require("@lute/process")
local system = require("@lute/system")

local tooling = {}

--- Whether this host is Windows: only there is `\` a path separator and `F:` a drive. On Unix both are legal characters of a
--- file name, so every path rule below takes the platform as an argument (default: this host's) to be tested for both.
tooling.windows = string.lower(system.os) == "windows_nt"

local SIGNALS: { [string]: number } = {
	SIGHUP = 1,
	SIGINT = 2,
	SIGQUIT = 3,
	SIGABRT = 6,
	SIGKILL = 9,
	SIGSEGV = 11,
	SIGPIPE = 13,
	SIGALRM = 14,
	SIGTERM = 15,
}

export type Result = process.ProcessResult
export type Options = { cwd: string?, env: { [string]: string }?, stdio: process.StdioKind? }

--- Runs `argv` with `env` added to this process's environment; captured unless `stdio` says otherwise.
function tooling.run(argv: { string }, options: Options?): Result
	local opts = options or {}
	local env: { [string]: string }? = nil
	if opts.env then
		local merged: { [string]: string } = {}
		for k, v in process.env do
			merged[k] = v
		end
		for k, v in opts.env do
			merged[k] = v
		end
		env = merged
	end
	local ok, result = pcall(process.run, argv, { cwd = opts.cwd, env = env, stdio = opts.stdio })
	if not ok then
		-- the program could not be started (not found, not executable): as a shell reports it
		return { stdout = "", stderr = tostring(result), ok = false, exitcode = 127, signal = nil }
	end
	-- Lute reports a child killed by a signal as exitcode 0 with `signal` set and `ok` false: a shell would say 128 + the
	-- signal, and a step that did not complete must not read as success
	if result.signal ~= nil and result.exitcode == 0 then
		local number = tonumber(result.signal) or SIGNALS[string.upper(tostring(result.signal))] or 1
		return { stdout = result.stdout, stderr = result.stderr, ok = false, exitcode = 128 + number, signal = result.signal }
	end
	return result
end

--- The argv that runs `script` with this same runtime (`process.execPath()`), then `...`. neoc refuses a module its caller
--- has not allowed, so under neoc the child is granted what the repository's tooling uses; Lute has no such gate.
function tooling.selfRun(script: string, ...: string): { string }
	local runtime = process.execPath()
	local name = string.lower(string.match(runtime, "([^/\]*)$") or runtime)
	local argv = { runtime, "run" }
	if string.find(name, "neoc", 1, true) then
		table.insert(argv, "--no-prompt")
		table.insert(argv, "--allow")
		table.insert(argv, "@lute/fs,@lute/process,@lute/system,@lute/task")
	end
	table.insert(argv, script)
	for _, a in { ... } do
		table.insert(argv, a)
	end
	return argv
end

--- Runs a shell command line (sh -c).
function tooling.sh(command: string, options: Options?): Result
	return tooling.run({ "sh", "-c", command }, options)
end

--- Writes to stderr, with a newline.
function tooling.eprint(message: string)
	local told = tooling.run({ "sh", "-c", 'printf "%s\\n" "$TOOLING_MESSAGE" >&2' },{ stdio = "inherit", env = { TOOLING_MESSAGE = message } })
	if told.exitcode == 0 then
		return
	end
	-- no `sh` (a Windows host without Git's Unix tools on PATH), or it failed: PowerShell writes it, and a message no shell
	-- can write goes to stdout, so a diagnostic is never lost
	if tooling.windows then
		local ps = tooling.run(
			{ "powershell", "-NoProfile", "-NonInteractive", "-Command", "[Console]::Error.WriteLine($env:TOOLING_MESSAGE)" },
			{ stdio = "inherit", env = { TOOLING_MESSAGE = message } }
		)
		if ps.exitcode == 0 then
			return
		end
	end
	print(message)
end

--- Runs `main` and exits with its status (a number it returns, else 0); an error it raises is printed to stderr, exit 1.
function tooling.guard(main: () -> number?)
	local ok, result = xpcall(main, debug.traceback)
	if not ok then
		tooling.eprint(tostring(result))
		process.exit(1)
	end
	process.exit(if typeof(result) == "number" then result else 0)
end

--- Is this script the one Lute was asked to run (and not a module a test required)?
function tooling.isMain(name: string): boolean
	local arg1 = process.args[1] or ""
	return string.sub(arg1, -#name) == name
end

function tooling.exists(path: string): boolean
	return fs.exists(path)
end

function tooling.isDir(path: string): boolean
	return fs.exists(path) and fs.type(path) == "dir"
end

function tooling.isFile(path: string): boolean
	return fs.exists(path) and fs.type(path) == "file"
end

--- The text of a file, or nil when it cannot be read.
function tooling.read(path: string): string?
	local ok, text = pcall(fs.readFileToString, path)
	if ok then
		return text
	end
	return nil
end

--- Writes a file, making its folder first.
function tooling.writeFile(path: string, text: string)
	local dir = string.match(path, "^(.*)[/\][^/\]*$")
	if dir and dir ~= "" and not fs.exists(dir) then
		fs.createDirectory(dir, { makeParents = true })
	end
	fs.writeStringToFile(path, text)
end

local tempCounter = 0

--- A new temporary folder, made with the file system API (no `mktemp`, which on Windows is a POSIX tool that prints
--- POSIX paths native programs cannot open).
function tooling.mktemp(prefix: string): string
	local base = process.env.TMPDIR or process.env.TEMP or process.env.TMP or "/tmp"
	base = string.gsub(base, "[/\]+$", "")
	for _ = 1, 100 do
		tempCounter += 1
		local suffix = string.format("%x%x%d", math.floor(os.clock() * 1e6) % 0xFFFFFF, math.random(0, 0xFFFFFF), tempCounter)
		local path = `{base}/{prefix}.{suffix}`
		if not fs.exists(path) then
			local ok = pcall(fs.createDirectory, path, { makeParents = true })
			if ok then
				return path
			end
		end
	end
	error(`cannot create a temporary folder in {base}`)
end

--- rm -rf, after making the tree writable.
function tooling.rmrf(path: string)
	if not fs.exists(path) then
		return
	end
	if pcall(fs.removeDirectory, path, { recursive = true }) then
		return
	end
	-- read-only entries (a Cargo registry, a git object store): make the tree writable and retry with the shell
	tooling.run({ "chmod", "-R", "u+w", path })
	tooling.run({ "rm", "-rf", path })
end

--- Every file under `dir` (recursively), as paths relative to `dir`, in no particular order; a folder that cannot be
--- listed is skipped, as `os.walk` does.
function tooling.walk(dir: string, prefix: string?, into: { string }?): { string }
	local found = into or {}
	local ok, entries = pcall(fs.listDirectory, dir)
	if not ok then
		return found
	end
	for _, entry in entries do
		local rel = (prefix or "") .. entry.name
		if entry.type == "dir" then
			tooling.walk(`{dir}/{entry.name}`, `{rel}/`, found)
		else
			table.insert(found, rel)
		end
	end
	return found
end

function tooling.trim(text: string): string
	local trimmed = string.gsub(text, "^%s+", "")
	trimmed = string.gsub(trimmed, "%s+$", "")
	return trimmed
end

--- Lines of a text, as Python's `splitlines` gives them (no final empty line).
function tooling.lines(text: string): { string }
	local out = {}
	for line in string.gmatch(text, "([^\n]*)\n") do
		table.insert(out, line)
	end
	local tail = string.match(text, "([^\n]+)$")
	if tail then
		table.insert(out, tail)
	end
	return out
end

function tooling.split(text: string, sep: string): { string }
	local out = {}
	local from = 1
	while true do
		local at = string.find(text, sep, from, true)
		if not at then
			table.insert(out, string.sub(text, from))
			break
		end
		table.insert(out, string.sub(text, from, at - 1))
		from = at + #sep
	end
	return out
end

function tooling.contains(text: string, needle: string): boolean
	return string.find(text, needle, 1, true) ~= nil
end

function tooling.startsWith(text: string, prefix: string): boolean
	return string.sub(text, 1, #prefix) == prefix
end

function tooling.endsWith(text: string, suffix: string): boolean
	return suffix == "" or string.sub(text, -#suffix) == suffix
end

--- The sorted keys of a map.
function tooling.keys(map: { [string]: any }): { string }
	local out = {}
	for k in map do
		table.insert(out, k)
	end
	table.sort(out)
	return out
end

--- A path with forward slashes only, as Cargo writes it on Windows. On Unix a backslash is part of a name and nothing changes.
function tooling.slashes(path: string, windows: boolean?): string
	if windows == nil then
		windows = tooling.windows
	end
	if not windows then
		return path
	end
	return (string.gsub(path, "\\", "/"))
end

--- Is this (forward-slash) path absolute: `/x`; on Windows also `X:/x` and the UNC and extended forms (`//server/share`,
--- `//?/X:/x`), which start with two slashes anyway. `C:/x` is a relative name on Unix.
function tooling.isAbsolute(path: string, windows: boolean?): boolean
	if windows == nil then
		windows = tooling.windows
	end
	return string.sub(path, 1, 1) == "/" or (windows and string.match(path, "^%a:/") ~= nil)
end

--- The lexical normal form of an absolute path (no `.` or `..` parts). On Windows the drive stays the first part
--- (`F:/a/b`, not `/F:/a/b`) and a UNC (`//server/share`) or extended (`//?/F:`) prefix is kept whole; `..` never climbs
--- out of it.
function tooling.normalize(path: string, windows: boolean?): string
	if windows == nil then
		windows = tooling.windows
	end
	path = tooling.slashes(path, windows)
	local prefix = ""
	local rest = path
	if windows then
		local extended = string.match(path, "^(//%?/%a:)/")
		local unc = string.match(path, "^(//[^/%?][^/]*/[^/]+)")
		local drive = string.match(path, "^(%a:)/")
		if extended then
			prefix = extended
		elseif unc then
			prefix = unc
		elseif drive then
			prefix = drive
		end
		rest = string.sub(path, #prefix + 1)
	end
	local out: { string } = {}
	for _, part in tooling.split(rest, "/") do
		if part == "" or part == "." then
			continue
		elseif part == ".." then
			table.remove(out)
		else
			table.insert(out, part)
		end
	end
	return prefix .. "/" .. table.concat(out, "/")
end

--- `crates/...` from a coverage report's source path (what follows its last `/crates/`), whatever separator the host wrote.
function tooling.crateRelative(path: string, windows: boolean?): string
	path = tooling.slashes(path, windows)
	local last = nil
	local from = 1
	while true do
		local at = string.find(path, "/crates/", from, true)
		if at == nil then
			break
		end
		last = at
		from = at + 1
	end
	if last then
		return "crates/" .. string.sub(path, last + #"/crates/")
	end
	return path
end

--- The folder (below `root`, forward slashes) of the workspace member whose exact package ID is `id`, from `cargo metadata
--- --no-deps`'s JSON (`workspace_members` ids and each package's `manifest_path`), or nil when no member has that ID or its
--- manifest lies outside `root`. The ID is what `cargo pkgid -p <spec>` printed for the caller's spec (`name`,
--- `name@version`, a URL: whatever Cargo accepts), so a spec is resolved by Cargo and never re-parsed here. The manifest path
--- is compared as a path, not as the text of a URI, so a drive, backslashes and a space in the checkout's name are all fine;
--- `/repo2/...` is not below `/repo`; and on Windows the comparison ignores case, as the file system does.
function tooling.workspaceCrate(metadata: any, root: string, id: string, windows: boolean?): string?
	if windows == nil then
		windows = tooling.windows
	end
	local member: { [string]: boolean } = {}
	for _, id in metadata.workspace_members or {} do
		member[id] = true
	end
	local function fold(p: string): string
		return if windows then string.lower(p) else p
	end
	local base = tooling.normalize(root, windows)
	for _, pkg in metadata.packages or {} do
		if pkg.id == id and member[pkg.id] then
			local manifest = tooling.normalize(pkg.manifest_path, windows)
			local folder = string.match(manifest, "^(.*)/[^/]*$") or ""
			if fold(string.sub(folder, 1, #base + 1)) == fold(base .. "/") and #folder > #base + 1 then
				return string.sub(folder, #base + 2)
			end
			return nil
		end
	end
	return nil
end

--- The real path of an existing folder or file (`realpath`), or the path itself when it does not resolve.
function tooling.realpath(path: string): string
	-- Cargo reports Windows paths with backslashes
	path = string.gsub(path, "\\", "/")
	local made = tooling.run({ "realpath", path })
	if made.ok then
		local resolved = tooling.trim(made.stdout)
		-- Git Bash's realpath answers /c/Users/x; a native program (neoc, Lute, cargo) needs C:/Users/x
		local drive, rest = string.match(resolved, "^/(%a)/(.*)$")
		if drive and process.env.OS == "Windows_NT" then
			return `{string.upper(drive)}:/{rest}`
		end
		return resolved
	end
	return path
end

return tooling

--!nonstrict
-- The kit's base: constants, errors, output, processes, paths and files, the Kit (this image) and the Config
-- (bench/kit.toml). What Python's standard library gave the kit (os, subprocess, pathlib, shutil, tempfile,
-- platform) is here as small functions on K, and every other part of the kit calls them through K, so a test can
-- put a stand-in in their place, as the Python tests patched `kit.subprocess.run` and `kit.NEOC`.

local crypto = require("@lute/crypto")
local fs = require("@lute/fs")
local io = require("@lute/io")
local process = require("@lute/process")
local system = require("@lute/system")

local json = require("../lib/json")
local regex = require("../lib/regex")
local toml = require("../lib/toml")

return function(K)
	K.json = json
	K.toml = toml
	K.regex = regex

	-- -------------------------------------------------------------------------------------------- environment

	-- The environment the kit reads and hands to what it runs: a copy, so a test can change it freely (Python's os.environ).
	local environ = {}
	for key, value in process.env do
		environ[key] = value
	end
	K.environ = environ

	function K.getenv(name: string): string?
		return K.environ[name]
	end

	--- `dict(os.environ, **overlay)`: a copy of the environment with `overlay` put over it.
	function K.env_with(overlay)
		local copy = {}
		for key, value in K.environ do
			copy[key] = value
		end
		for key, value in overlay or {} do
			copy[key] = value
		end
		return copy
	end

	K.KIT = K.getenv("KIT_HOME") or "/opt/kit"
	K.CACHE = K.getenv("KIT_CACHE") or "/cache"
	K.NEOC = K.getenv("KIT_NEOC") or "neoc"
	K.LUAJIT = K.getenv("KIT_LUAJIT") or "/usr/local/openresty/luajit/bin/luajit"
	K.LUALIB = K.getenv("KIT_LUALIB") or "/usr/local/openresty/lualib"
	K.RESTY = K.getenv("KIT_RESTY") or "/usr/local/openresty/bin/resty"
	K.NEOC_REPO = "https://github.com/flying-dice/neoc"
	K.IMAGE = "ghcr.io/flying-dice/neoc-module-kit"
	-- The Lute release every `lute` reference runs on; the binary is the one named by LUTE (or kit.toml), never a PATH lookup.
	K.LUTE_VERSION = K.getenv("KIT_LUTE_VERSION") or "1.0.0"
	-- The binaries inside Lute v1.0.0's published arm64 release assets (lute-linux-aarch64.zip, lute-macos-aarch64.zip), by
	-- SHA-256: the digests scripts/lute.sh pins as `binsha` for linux-aarch64 and macos-aarch64. Lute's arm64 release job
	-- loses the Release build type, so both run plain Luau 4-5x slower than v1.0.0 built as a release, and a benchmark
	-- against them would call neoc fast: the kit refuses them for benchmarking
	-- (.issues/lute/the-arm64-release-binary-is-unoptimised.md). THIS MATCH COVERS v1.0.0 ONLY: a new pin (KIT_LUTE_VERSION,
	-- scripts/lute.sh) needs the digests of its published arm64 binaries added here, or the kit would measure against them.
	K.LUTE_UNOPTIMISED = {
		["c234850e8a27354607267eb256507db54cd79457f3b7f97d374b2c1d9ca0d088"] = "linux-aarch64",
		["81b7c90607eee182218483668d11ca0181a463f3a7a9b95f911df3e965f03aef"] = "macos-aarch64",
	}
	-- The namespaces neoc and Lute own (decision 033): a module takes none of them as its name or alias, spelled and cased as
	-- neoc's resolver takes them. Luau's alias lookup ignores case, and neoc's resolver (crates/neoc-vm-core/src/
	-- luau_require.rs, `to_alias_override`) lowercases the alias and answers `lute` from neoc_vm_core::lute (its ALIAS),
	-- `neoc` from neoc_vm_core::modules (its ALIAS: neoc's own library, `@neoc/fs`) and `std` and `batteries` from
	-- neoc_vm_lute::MOUNTS before it looks at any .luaurc or .config.luau.
	-- test_neoc_kit.luau reads those sources and runs neoc itself, and fails when they and this list differ.
	K.RESERVED_NAMESPACES = { "neoc", "lute", "std", "batteries" }
	K.REFERENCE_KINDS = { "openresty", "lua", "lute" }
	K.RELEASE = regex.compile([[^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$]])

	-- ----------------------------------------------------------------------------------------------- errors

	--- `raise SystemExit(message)`: the message goes to stderr, the exit status is 1.
	function K.system_exit(message: string)
		error({ kind = "SystemExit", message = message })
	end

	--- `raise Drift(message)`: a SystemExit that `main` turns into status 2.
	function K.drift(message: string)
		error({ kind = "Drift", message = message })
	end

	function K.is_drift(err): boolean
		return type(err) == "table" and err.kind == "Drift"
	end

	function K.is_system_exit(err): boolean
		return type(err) == "table" and (err.kind == "SystemExit" or err.kind == "Drift")
	end

	--- The text of a raised error, as Python's str(exception).
	function K.message(err): string
		if type(err) == "table" then
			return tostring(err.message)
		end
		return tostring(err)
	end

	-- ---------------------------------------------------------------------------------------------- output

	local stderrHandle = nil
	local stderrTried = false

	--- Writes to standard error. Lute v1.0.0 has no stderr of its own: the stream is opened as a file (append, so that
	--- a redirect to a file is never truncated), and a child shell writes it where that cannot be done.
	function K.err_write(text: string)
		if not stderrTried then
			stderrTried = true
			local ok, handle = pcall(fs.open, "/dev/stderr", "a")
			if ok then
				stderrHandle = handle
			end
		end
		if stderrHandle then
			fs.write(stderrHandle, text)
			return
		end
		process.run({ "sh", "-c", 'printf "%s" "$1" >&2', "sh", text }, { stdio = "inherit" })
	end

	function K.out_write(text: string)
		io.write(text)
	end

	--- Python's print to stdout.
	function K.print(text: string)
		K.out_write(text .. "\n")
	end

	function K.log(message: string)
		K.err_write(message .. "\n")
	end

	-- ---------------------------------------------------------------------------------------- python-ish text

	--- Python's repr() of a string.
	function K.repr(text: string): string
		local quote = "'"
		if string.find(text, "'", 1, true) and not string.find(text, '"', 1, true) then
			quote = '"'
		end
		local escaped = string.gsub(text, "[\\\n\r\t" .. quote .. "]", function(c)
			if c == "\\" then
				return "\\\\"
			elseif c == "\n" then
				return "\\n"
			elseif c == "\r" then
				return "\\r"
			elseif c == "\t" then
				return "\\t"
			end
			return "\\" .. c
		end)
		return quote .. escaped .. quote
	end

	--- str(x) for the values the kit puts in messages: None, numbers, strings.
	function K.str(value): string
		if value == nil or value == json.null then
			return "None"
		elseif type(value) == "number" then
			if value == math.floor(value) and math.abs(value) < 1e15 then
				return string.format("%d", value)
			end
			for precision = 15, 17 do
				local text = string.format("%." .. precision .. "g", value)
				if tonumber(text) == value then
					return text
				end
			end
		end
		return tostring(value)
	end

	--- `{n:,.0f}`-style grouping of the integer part.
	function K.commas(text: string): string
		local sign, digits, rest = string.match(text, "^([+-]?)(%d+)(.*)$")
		if not digits then
			return text
		end
		local grouped = string.reverse((string.gsub(string.reverse(digits), "(%d%d%d)", "%1,")))
		grouped = string.gsub(grouped, "^,", "")
		return sign .. grouped .. rest
	end

	function K.startswith(text: string, prefix: string): boolean
		return string.sub(text, 1, #prefix) == prefix
	end

	function K.endswith(text: string, suffix: string): boolean
		return suffix == "" or string.sub(text, -#suffix) == suffix
	end

	function K.removeprefix(text: string, prefix: string): string
		return if K.startswith(text, prefix) then string.sub(text, #prefix + 1) else text
	end

	function K.removesuffix(text: string, suffix: string): string
		return if suffix ~= "" and K.endswith(text, suffix) then string.sub(text, 1, #text - #suffix) else text
	end

	function K.strip(text: string): string
		return (string.gsub(string.gsub(text, "^%s+", ""), "%s+$", ""))
	end

	--- Python's str.splitlines (\n, \r\n and \r end a line; no empty last line).
	function K.splitlines(text: string)
		local lines = {}
		local i = 1
		local n = #text
		while i <= n do
			local stop = string.find(text, "[\r\n]", i)
			if not stop then
				table.insert(lines, string.sub(text, i))
				break
			end
			table.insert(lines, string.sub(text, i, stop - 1))
			if string.sub(text, stop, stop + 1) == "\r\n" then
				i = stop + 2
			else
				i = stop + 1
			end
		end
		return lines
	end

	--- text.split() on white space.
	function K.words(text: string)
		local out = {}
		for word in string.gmatch(text, "%S+") do
			table.insert(out, word)
		end
		return out
	end

	--- text.split(sep, 1): (before, after) or (text, nil).
	function K.partition(text: string, sep: string)
		local start, stop = string.find(text, sep, 1, true)
		if not start then
			return text, nil
		end
		return string.sub(text, 1, start - 1), string.sub(text, stop + 1)
	end

	function K.contains(list, value): boolean
		return table.find(list, value) ~= nil
	end

	function K.copy_list(list)
		return table.clone(list)
	end

	function K.extend(list, more)
		for _, item in more do
			table.insert(list, item)
		end
		return list
	end

	function K.sorted_keys(map)
		local keys = {}
		for key in map do
			table.insert(keys, key)
		end
		table.sort(keys, function(a, b)
			return tostring(a) < tostring(b)
		end)
		return keys
	end

	function K.is_empty_list(value): boolean
		return type(value) == "table" and next(value) == nil
	end

	function K.median(values)
		local sorted = table.clone(values)
		table.sort(sorted)
		local n = #sorted
		if n == 0 then
			error({ kind = "StatisticsError", message = "no median for empty data" })
		end
		if n % 2 == 1 then
			return sorted[(n + 1) / 2]
		end
		return (sorted[n / 2] + sorted[n / 2 + 1]) / 2
	end

	-- ------------------------------------------------------------------------------------------------ paths

	local P = {}
	K.path = P

	function P.isabs(path: string): boolean
		return string.sub(path, 1, 1) == "/"
	end

	--- Lexical normalisation: no `.`, no empty parts, `..` folded where it can be.
	function P.normalize(path: string): string
		local absolute = P.isabs(path)
		local parts = {}
		for part in string.gmatch(path, "[^/]+") do
			if part == ".." then
				if #parts > 0 and parts[#parts] ~= ".." then
					table.remove(parts)
				elseif not absolute then
					table.insert(parts, "..")
				end
			elseif part ~= "." then
				table.insert(parts, part)
			end
		end
		local joined = table.concat(parts, "/")
		if absolute then
			return "/" .. joined
		end
		return if joined == "" then "." else joined
	end

	--- Python's Path(a) / b: an absolute b replaces a.
	function P.join(base: string, ...: string): string
		local result = base
		for _, part in { ... } do
			part = tostring(part)
			if P.isabs(part) then
				result = part
			elseif result == "" or result == "." then
				result = part
			elseif string.sub(result, -1) == "/" then
				result ..= part
			else
				result ..= "/" .. part
			end
		end
		return result
	end

	function P.dirname(path: string): string
		local stripped = if #path > 1 then string.gsub(path, "/+$", "") else path
		local parent = string.match(stripped, "^(.*)/[^/]*$")
		if parent == nil then
			return "."
		end
		return if parent == "" then "/" else parent
	end

	function P.basename(path: string): string
		local stripped = if #path > 1 then string.gsub(path, "/+$", "") else path
		return string.match(stripped, "([^/]*)$") or ""
	end

	--- Path.stem
	function P.stem(path: string): string
		local name = P.basename(path)
		local stem = string.match(name, "^(.+)%.[^.]*$")
		return stem or name
	end

	function P.absolute(path: string): string
		return P.normalize(if P.isabs(path) then path else P.join(process.cwd(), path))
	end

	function P.is_dir(path: string): boolean
		local ok, kind = pcall(fs.type, path)
		return ok and kind == "dir"
	end

	function P.is_file(path: string): boolean
		local ok, kind = pcall(fs.type, path)
		return ok and kind == "file"
	end

	function P.exists(path: string): boolean
		return fs.exists(path)
	end

	function P.is_symlink(path: string): boolean
		local parent, name = P.dirname(path), P.basename(path)
		local ok, entries = pcall(fs.listdir, parent)
		if not ok then
			return false
		end
		for _, entry in entries do
			if entry.name == name then
				return entry.type == "link"
			end
		end
		return false
	end

	function P.readlink(path: string): string?
		local done = process.run({ "readlink", path })
		if done.exitcode ~= 0 then
			return nil
		end
		return (string.gsub(done.stdout, "\n$", ""))
	end

	--- Path.resolve(): absolute, `..` folded, symbolic links followed (those that exist).
	function P.resolve(path: string): string
		-- Components are taken in filesystem order, as Python's resolve does: `..` is the parent of where the walk
		-- is by then, after the symbolic links before it, never a lexical fold.
		local walking = {}
		local function parts(text: string)
			local list = {}
			for part in string.gmatch(text, "[^/]+") do
				table.insert(list, part)
			end
			return list
		end
		if not P.isabs(path) then
			K.extend(walking, parts(process.cwd()))
		end
		K.extend(walking, parts(path))
		local pending = {} -- a stack: the next component is last
		for index = #walking, 1, -1 do
			table.insert(pending, walking[index])
		end
		local current = {}
		local links = 0
		while #pending > 0 do
			local part = table.remove(pending)
			if part == "." then
				continue
			elseif part == ".." then
				table.remove(current)
				continue
			end
			local candidate = "/" .. table.concat(current, "/") .. (if #current > 0 then "/" else "") .. part
			if links < 40 and P.is_symlink(candidate) then
				local target = P.readlink(candidate)
				if target then
					links += 1
					if P.isabs(target) then
						current = {}
					end
					local targetParts = parts(target)
					for index = #targetParts, 1, -1 do
						table.insert(pending, targetParts[index])
					end
					continue
				end
			end
			table.insert(current, part)
		end
		return "/" .. table.concat(current, "/")
	end

	--- os.path.relpath(path, start) for paths below start (what the kit prints); else the path itself.
	function P.relative_to(path: string, base: string): string?
		local prefix = if string.sub(base, -1) == "/" then base else base .. "/"
		if path == base then
			return "."
		end
		if string.sub(path, 1, #prefix) == prefix then
			return string.sub(path, #prefix + 1)
		end
		return nil
	end

	function P.is_relative_to(path: string, base: string): boolean
		return P.relative_to(path, base) ~= nil
	end

	-- ------------------------------------------------------------------------------------------------- files

	--- The text of a file, or nil when it cannot be read or is not valid UTF-8 (`read_text` in the Python kit).
	function K.read_text(path: string): string?
		local ok, text = pcall(function()
			local handle = fs.open(path, "r")
			local contents = fs.read(handle)
			fs.close(handle)
			return contents
		end)
		if not ok or not utf8.len(text) then
			return nil
		end
		return text
	end

	--- The bytes of a file; raises OSError when it cannot be read.
	function K.read_bytes(path: string): string
		local ok, text = pcall(function()
			local handle = fs.open(path, "r")
			local contents = fs.read(handle)
			fs.close(handle)
			return contents
		end)
		if not ok then
			error({ kind = "OSError", message = tostring(text) })
		end
		return text
	end

	function K.write_text(path: string, text: string)
		local handle = fs.open(path, "w+")
		fs.write(handle, text)
		fs.close(handle)
	end

	function K.append_text(path: string, text: string)
		if not fs.exists(path) then
			K.write_text(path, "")
		end
		local handle = fs.open(path, "a")
		fs.write(handle, text)
		fs.close(handle)
	end

	function K.mkdir_p(path: string)
		local parts = {}
		local current = if P.isabs(path) then "/" else "."
		for part in string.gmatch(path, "[^/]+") do
			current = P.join(current, part)
			if not fs.exists(current) then
				fs.mkdir(current)
			end
		end
	end

	function K.remove_file(path: string)
		pcall(fs.remove, path)
	end

	--- shutil.rmtree(path, ignore_errors=True)
	function K.rmtree(path: string)
		if not fs.exists(path) and not P.is_symlink(path) then
			return
		end
		local done = process.run({ "rm", "-rf", path })
		return done
	end

	function K.listdir(path: string)
		local ok, entries = pcall(fs.listdir, path)
		if not ok then
			return {}
		end
		return entries
	end

	--- Every file below `folder` whose name matches `suffix` (`*.rs`, `*.feature`), sorted; none when it is no folder.
	function K.rglob(folder: string, suffix: string)
		local found = {}
		if not P.is_dir(folder) then
			return found
		end
		local function walk(dir: string)
			for _, entry in K.listdir(dir) do
				local full = P.join(dir, entry.name)
				local kind = entry.type
				if kind == "link" then
					-- a symbolic link to a folder is not entered (nor was it by Python's rglob); one to a file matches
					kind = if P.is_dir(full) then "linked folder" else if P.is_file(full) then "file" else "other"
				end
				if kind == "dir" then
					walk(full)
				elseif kind == "file" and K.endswith(entry.name, suffix) then
					table.insert(found, full)
				end
			end
		end
		walk(folder)
		table.sort(found)
		return found
	end

	--- The files directly in `folder` matching a shell pattern (`*.y*ml`), sorted.
	function K.glob(folder: string, pattern: string)
		local expression = regex.compile("^" .. string.gsub(string.gsub(regex.escape(pattern), "\\%*", ".*"), "\\%?", ".") .. "$")
		local found = {}
		for _, entry in K.listdir(folder) do
			if expression:match(entry.name) then
				table.insert(found, P.join(folder, entry.name))
			end
		end
		table.sort(found)
		return found
	end

	--- shutil.copytree(src, dst, ignore=ignore_patterns(skip)): `skip` names are left out at every level.
	function K.copytree(src: string, dst: string, skip: string?)
		K.mkdir_p(dst)
		for _, entry in K.listdir(src) do
			if entry.name ~= skip then
				local from, to = P.join(src, entry.name), P.join(dst, entry.name)
				local kind = entry.type
				if kind == "link" then
					kind = if P.is_dir(from) then "dir" else "file"
				end
				if kind == "dir" then
					K.copytree(from, to, skip)
				else
					fs.copy(from, to)
				end
			end
		end
	end

	--- shutil.copy2(src, dst) (the file's mode is kept: the copy is the same file, written again).
	function K.copy_file(src: string, dst: string)
		fs.copy(src, dst)
	end

	--- os.access(path, os.X_OK) for a file.
	function K.is_executable(path: string): boolean
		return process.run({ "test", "-x", path }).exitcode == 0
	end

	function K.chmod(path: string, mode: string)
		process.run({ "chmod", mode, path })
	end

	--- tempfile.mkdtemp(prefix=...): a new folder under the system's temporary folder.
	function K.mkdtemp(prefix: string): string
		local base = K.tempdir or K.getenv("TMPDIR") or system.tmpdir()
		base = string.gsub(base, "/+$", "")
		local done = process.run({ "mktemp", "-d", base .. "/" .. prefix .. "XXXXXX" })
		if done.exitcode ~= 0 then
			K.system_exit("cannot make a temporary folder in " .. base)
		end
		return (string.gsub(done.stdout, "\n$", ""))
	end

	--- The first program called `name` on PATH (shutil.which), or nil.
	function K.which(name: string): string?
		if string.find(name, "/", 1, true) then
			return if K.is_executable(name) and P.is_file(name) then name else nil
		end
		for dir in string.gmatch(K.getenv("PATH") or "", "[^:]+") do
			local candidate = P.join(dir, name)
			if P.is_file(candidate) and K.is_executable(candidate) then
				return candidate
			end
		end
		return nil
	end

	--- hashlib.sha256(bytes).hexdigest()
	function K.sha256_hex(bytes: string): string
		local digest = crypto.digest(crypto.hash.sha256, bytes)
		local hex = {}
		for i = 0, buffer.len(digest) - 1 do
			table.insert(hex, string.format("%02x", buffer.readu8(digest, i)))
		end
		return table.concat(hex)
	end

	--- secrets.token_hex(count)
	function K.token_hex(count: number): string
		local key = crypto.secretbox.keygen()
		local hex = {}
		for i = 0, count - 1 do
			table.insert(hex, string.format("%02x", buffer.readu8(key, i)))
		end
		return table.concat(hex)
	end

	-- -------------------------------------------------------------------------------------------- processes

	local SIGNALS = { SIGHUP = 1, SIGINT = 2, SIGQUIT = 3, SIGILL = 4, SIGTRAP = 5, SIGABRT = 6, SIGBUS = 7, SIGFPE = 8, SIGKILL = 9, SIGUSR1 = 10, SIGSEGV = 11, SIGUSR2 = 12, SIGPIPE = 13, SIGALRM = 14, SIGTERM = 15 }

	--- A finished child's status. Lute can report exitcode 0 with `signal` set for a child a signal killed: that is a
	--- failure, 128 + the signal's number, as a shell reports it.
	function K.exit_status(done): number
		if done.signal ~= nil and done.signal ~= "" and done.signal ~= 0 then
			local number = if type(done.signal) == "number" then done.signal else SIGNALS[string.upper(tostring(done.signal))] or SIGNALS["SIG" .. string.upper(tostring(done.signal))] or 0
			if done.exitcode == 0 or done.exitcode == nil then
				return 128 + number
			end
		end
		return done.exitcode
	end

	--- Python's subprocess.run: `kwargs` has capture_output (else the child shares this process's streams), check,
	--- cwd and env (the whole environment; default: this one). Returns { returncode, stdout, stderr }. A program that
	--- cannot be started raises { kind = "OSError" }; a non-zero status with check raises { kind = "CalledProcessError" }.
	function K.subprocess_run(command, kwargs)
		kwargs = kwargs or {}
		local argv = {}
		for _, word in command do
			table.insert(argv, tostring(word))
		end
		local env = kwargs.env or K.environ
		-- A program that cannot be started is refused here, as an OSError (a shell or `env` would only answer 127).
		local program = argv[1]
		local found = false
		if string.find(program, "/", 1, true) then
			found = P.is_file(program) and K.is_executable(program)
		else
			for dir in string.gmatch(env.PATH or process.env.PATH or "", "[^:]+") do
				local candidate = P.join(dir, program)
				if P.is_file(candidate) and K.is_executable(candidate) then
					found = true
					break
				end
			end
		end
		if not found then
			error({ kind = "OSError", message = "Failed to spawn process: no such file or directory: " .. program })
		end
		-- Lute merges `env` into the parent's environment, so a variable left out of it is still set in the child:
		-- the ones this process has and `env` has not are unset by `env -u`.
		local launch = argv
		local removed = {}
		for key in process.env do
			if env[key] == nil then
				table.insert(removed, key)
			end
		end
		if #removed > 0 then
			table.sort(removed)
			launch = { "env" }
			for _, key in removed do
				table.insert(launch, "-u")
				table.insert(launch, key)
			end
			K.extend(launch, argv)
		end
		local result
		if kwargs.capture_output then
			-- Lute's process.run can close the pipes at the child's exit before their end is read, so a large output
			-- comes back short: the child writes into files, which are read once it has exited. A `timeout` (seconds) is
			-- a watchdog in the shell: it kills the child and the call raises { kind = "SubprocessError" }.
			local scratch = K.mkdtemp("neoc-kit-run-")
			local script = 'out=$1; err=$2; limit=$3; flag=$4; shift 4\n'
				.. 'if [ "$limit" = 0 ]; then exec "$@" >"$out" 2>"$err"; fi\n'
				.. '"$@" >"$out" 2>"$err" & pid=$!\n'
				.. '( sleep "$limit"; : > "$flag"; kill -9 "$pid" 2>/dev/null ) >/dev/null 2>&1 & dog=$!\n'
				.. 'wait "$pid"; rc=$?\n'
				.. 'kill "$dog" 2>/dev/null\n'
				.. 'exit "$rc"\n'
			local shell = { "sh", "-c", script, "sh", scratch .. "/out", scratch .. "/err", tostring(kwargs.timeout or 0), scratch .. "/timeout" }
			K.extend(shell, launch)
			local ok, done = pcall(process.run, shell, { cwd = kwargs.cwd, env = env, stdio = "none" })
			if not ok then
				K.rmtree(scratch)
				error({ kind = "OSError", message = tostring(done) })
			end
			if P.exists(scratch .. "/timeout") then
				K.rmtree(scratch)
				error({ kind = "SubprocessError", message = `Command '{table.concat(argv, " ")}' timed out after {kwargs.timeout} seconds` })
			end
			result = { returncode = K.exit_status(done), stdout = K.read_text(scratch .. "/out") or K.read_bytes(scratch .. "/out"), stderr = K.read_text(scratch .. "/err") or K.read_bytes(scratch .. "/err") }
			K.rmtree(scratch)
		else
			local ok, done = pcall(process.run, launch, { cwd = kwargs.cwd, env = env, stdio = "inherit" })
			if not ok then
				error({ kind = "OSError", message = tostring(done) })
			end
			result = { returncode = K.exit_status(done), stdout = "", stderr = "" }
		end
		if kwargs.check and result.returncode ~= 0 then
			error({
				kind = "CalledProcessError",
				message = "Command '" .. table.concat(argv, " ") .. "' returned non-zero exit status " .. result.returncode .. ".",
			})
		end
		return result
	end

	--- Runs `command` through `sh -c` (a pipeline), capturing its output.
	function K.shell_quote(word): string
		return "'" .. string.gsub(tostring(word), "'", "'\\''") .. "'"
	end

	--- `run(command, **kwargs)`: logs the command, runs it, raises when it fails.
	function K.run(command, kwargs)
		local words = {}
		for _, word in command do
			table.insert(words, tostring(word))
		end
		K.log("+ " .. table.concat(words, " "))
		kwargs = table.clone(kwargs or {})
		kwargs.check = true
		return K.subprocess_run(command, kwargs)
	end

	--- os.execvp: runs the program with this process's streams and ends with its status (Lute has no exec).
	function K.execvp(binary: string, argv)
		local rest = {}
		for index = 2, #argv do
			table.insert(rest, argv[index])
		end
		local command = { binary }
		K.extend(command, rest)
		local done = K.subprocess_run(command, {})
		process.exit(done.returncode)
	end

	function K.exit(code: number)
		process.exit(code)
	end

	-- ---------------------------------------------------------------------------------------------- platform

	function K.machine(): string
		local done = process.run({ "uname", "-m" })
		return K.strip(done.stdout)
	end

	function K.release(): string
		local done = process.run({ "uname", "-r" })
		return K.strip(done.stdout)
	end

	--- os.sched_getaffinity(0): the CPUs this process may run on.
	function K.sched_getaffinity()
		local done = process.run({ "sh", "-c", "taskset -pc $PPID 2>/dev/null" })
		local list = string.match(done.stdout, ":%s*([%d,%-]+)%s*$")
		local cpus = {}
		if done.exitcode == 0 and list then
			for part in string.gmatch(list, "[^,]+") do
				local a, b = string.match(part, "^(%d+)%-(%d+)$")
				if a then
					for cpu = tonumber(a), tonumber(b) do
						table.insert(cpus, cpu)
					end
				else
					table.insert(cpus, tonumber(part))
				end
			end
		end
		if #cpus == 0 then
			for cpu = 0, system.threadCount() - 1 do
				table.insert(cpus, cpu)
			end
		end
		return cpus
	end

	-- ------------------------------------------------------------------------------------------------- Kit

	local Kit = {}
	Kit.__index = Kit
	K.KitClass = Kit

	--- What this image is: its version (a NeoC release such as 0.3.0, or edge, pr-N, dev), the neoc it carries
	--- (version, commit, the module ABI it loads) and its gungraun-runner.
	function K.Kit()
		local self = setmetatable({}, Kit)
		self.version = K.getenv("NEOC_KIT_VERSION") or "dev"
		self.gungraun = K.getenv("NEOC_KIT_GUNGRAUN") or ""
		local done = K.subprocess_run({ K.NEOC, "--version" }, { capture_output = true })
		local lines = K.splitlines(done.stdout)
		local fields = {}
		for index = 2, #lines do
			local key, value = K.partition(lines[index], ": ")
			if value ~= nil then
				fields[key] = value
			end
		end
		if #lines > 0 then
			local words = K.words(lines[1])
			self.neoc = words[#words] or "unknown"
		else
			self.neoc = "unknown"
		end
		local commit = fields["commit"] or "unknown"
		self.commit = if commit == "unknown" then "" else commit
		self.abi = fields["module ABI"] or "unknown"
		self.parts = {}
		for _, part in K.words(self.abi) do
			local key, value = K.partition(part, "/")
			if value ~= nil then
				self.parts[key] = value
			end
		end
		self.release = K.RELEASE:match(self.version) ~= nil
		return self
	end

	function Kit:tag(): string?
		return if self.release then "v" .. self.version else nil
	end

	function Kit:describe(): string
		local commit = string.sub(self.commit, 1, 12)
		if commit == "" then
			commit = "unknown commit"
		end
		local runner = if self.gungraun ~= "" then ", gungraun-runner " .. self.gungraun else ""
		return `neoc-module-kit {self.version}: neoc {self.neoc} ({commit}), module ABI {self.abi}{runner}`
	end

	--- The Cargo.toml line that pins a NeoC crate (neoc-module, neoc-module-spec) to this kit's NeoC.
	function Kit:pin(name: string?): string
		name = name or "neoc-module"
		if self.release then
			return `{name} = \{ git = "{K.NEOC_REPO}", tag = "{self:tag()}" }`
		end
		if self.commit ~= "" then
			return `{name} = \{ git = "{K.NEOC_REPO}", rev = "{self.commit}" }`
		end
		return `{name} = \{ git = "{K.NEOC_REPO}", ... } at the NeoC commit this kit was built from`
	end

	--- pin(), as a message offers it: a dev build says that its revision has to be on GitHub before anyone else can
	--- build against it (a release pins a published tag, which always is).
	function Kit:advice(name: string?): string
		if self.release or self.commit == "" then
			return self:pin(name)
		end
		return `{self:pin(name)} (a dev build of NeoC: push that commit to {K.NEOC_REPO} first, or a fresh checkout cannot fetch it; a release pins its published tag)`
	end

	function Kit:report()
		return json.object({
			{ "image", `{K.IMAGE}:{self.version}` },
			{ "neoc", self.neoc },
			{ "commit", if self.commit ~= "" then self.commit else json.null },
			{ "abi", self.abi },
			{ "gungraun_runner", if self.gungraun ~= "" then self.gungraun else json.null },
		})
	end

	local cachedKit = nil

	function K.kit()
		if cachedKit == nil then
			cachedKit = K.Kit()
		end
		return cachedKit
	end

	-- --------------------------------------------------------------------------------------------- Config

	local Config = {}
	Config.__index = Config

	--- bench/kit.toml: the module, the references and how to bench them.
	function K.Config(path: string)
		local self = setmetatable({}, Config)
		self.path = P.resolve(path)
		if not P.is_file(self.path) and not P.isabs(path) then
			self.path = P.resolve(P.join("/work", path)) -- the repository root, from any folder in it
		end
		if not P.is_file(self.path) then
			K.system_exit(`{self.path} not found: run from the module repository or pass --config`)
		end
		self.dir = P.dirname(self.path)
		local text = K.read_text(self.path)
		if text == nil then
			error({ kind = "OSError", message = `cannot read {self.path}` })
		end
		local data = toml.loads(text)
		if data.module == nil then
			error({ kind = "KeyError", message = "module" })
		end
		self.module = data.module
		local references = data.reference
		if references == nil then
			error({ kind = "KeyError", message = "reference" })
		end
		if not toml.is_array(references) then
			references = { references } -- a single `[reference]` table
		end
		self.references = references
		for _, ref in self.references do
			if ref.kind == nil then
				ref.kind = "openresty"
			end
			if ref.name == nil then
				local source = ref.git or ref.kind
				source = string.gsub(source, "/+$", "")
				ref.name = string.match(source, "([^/]*)$")
			end
		end
		self.bench = data.bench or {}
		self.spec = data.spec or {}
		self.name = self.module.name
		self.script = self.bench.script or "bench.lua"
		self.out = P.join(self.dir, "out")
		self.lib = P.join(self.out, "lib")
		self.project = P.resolve(P.join(self.dir, self.module.path or "."))
		self.checked = false
		return self
	end

	function Config:reference(name: string)
		for _, ref in self.references do
			if ref.name == name then
				return ref
			end
		end
		local names = {}
		for _, ref in self.references do
			table.insert(names, ref.name)
		end
		K.system_exit(`no reference named {name}: {table.concat(names, ", ")}`)
	end
end

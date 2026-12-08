--!nonstrict
-- The small standard-library surface the benchmark tooling used from Python (json, statistics, hashlib, subprocess,
-- argparse, pathlib), written for Lute v1.0.0 so the tools keep their exact output (story 030: repository tooling is
-- Luau). Shared by crates/neoc/benchmarks and crates/neocloud/benchmarks.
--
-- Numbers: Luau has one number type. A number prints as an integer when it is integral and as Python's float repr
-- otherwise; code that must print a float with a whole value (Python's `12.0`) calls `pylib.float(x)`.

local crypto = require("@lute/crypto")
local fs = require("@lute/fs")
local process = require("@lute/process")
local time = require("@lute/time")
local system = require("@lute/system")

local pylib = {}

-- ---------------------------------------------------------------------------------------------------------------
-- Numbers

--- Python's repr(float): the shortest text that reads back as the same double, in Python's layout.
local function floatRepr(x: number): string
	if x ~= x then
		return "nan"
	elseif x == math.huge then
		return "inf"
	elseif x == -math.huge then
		return "-inf"
	elseif x == 0 then
		return if 1 / x < 0 then "-0.0" else "0.0"
	end
	local text
	for precision = 1, 17 do
		text = string.format("%." .. precision .. "e", x)
		if tonumber(text) == x then
			break
		end
	end
	local sign, digits, fraction, exponent = string.match(text, "^(-?)(%d)%.?(%d*)e([+-]%d+)$")
	local mantissa = digits .. fraction
	mantissa = string.gsub(mantissa, "0+$", "")
	if mantissa == "" then
		mantissa = "0"
	end
	local e = tonumber(exponent)
	local decpt = e + 1 -- position of the decimal point relative to the start of mantissa
	local body
	if e < -4 or e >= 16 then
		local m = string.sub(mantissa, 1, 1)
		if #mantissa > 1 then
			m = m .. "." .. string.sub(mantissa, 2)
		end
		body = m .. "e" .. (if e < 0 then "-" else "+") .. string.format("%02d", math.abs(e))
	elseif decpt <= 0 then
		body = "0." .. string.rep("0", -decpt) .. mantissa
	elseif decpt >= #mantissa then
		body = mantissa .. string.rep("0", decpt - #mantissa) .. ".0"
	else
		body = string.sub(mantissa, 1, decpt) .. "." .. string.sub(mantissa, decpt + 1)
	end
	return sign .. body
end
pylib.floatRepr = floatRepr

local FloatBox = {}
FloatBox.__index = FloatBox

--- A value that always prints as a Python float (`12.0`).
function pylib.float(x: number)
	return setmetatable({ value = x }, FloatBox)
end

local function isFloatBox(v)
	return type(v) == "table" and getmetatable(v) == FloatBox
end
pylib.isFloat = isFloatBox

--- Python's str()/repr() of a number: ints without a point, other numbers as a float repr.
local function numberRepr(x: number): string
	if x == math.floor(x) and math.abs(x) < 9.2e18 then
		return string.format("%.0f", x)
	end
	return floatRepr(x)
end
pylib.numberRepr = numberRepr

--- Python's `f"{x:.{digits}f}"`.
function pylib.fixed(x: number, digits: number): string
	return string.format("%." .. digits .. "f", x)
end

--- Python's `f"{x:.{digits}%}"`.
function pylib.percent(x: number, digits: number): string
	return string.format("%." .. digits .. "f%%", x * 100)
end

--- Python's `f"{x:+.{digits}%}"`.
function pylib.signedPercent(x: number, digits: number): string
	return string.format("%+." .. digits .. "f%%", x * 100)
end

--- Python's round(x, digits) (a float); correctly rounded, ties to even on the exact binary value.
function pylib.round(x: number, digits: number): number
	return tonumber(string.format("%." .. digits .. "f", x)) :: number
end

--- Python's round(x) for a float: ties to even.
function pylib.roundInt(x: number): number
	local f = math.floor(x)
	local d = x - f
	if d > 0.5 then
		return f + 1
	elseif d < 0.5 then
		return f
	end
	return if f % 2 == 0 then f else f + 1
end

function pylib.isFinite(x): boolean
	return type(x) == "number" and x == x and x ~= math.huge and x ~= -math.huge
end

function pylib.isInt(x): boolean
	return type(x) == "number" and x == math.floor(x) and x == x and math.abs(x) ~= math.huge
end

-- ---------------------------------------------------------------------------------------------------------------
-- statistics

function pylib.median(values: { number }): number
	local n = #values
	assert(n > 0, "no median for empty data")
	local sorted = table.clone(values)
	table.sort(sorted)
	if n % 2 == 1 then
		return sorted[(n + 1) / 2]
	end
	return (sorted[n / 2] + sorted[n / 2 + 1]) / 2
end

function pylib.mean(values: { number }): number
	local sum = 0
	for _, v in values do
		sum += v
	end
	return sum / #values
end

function pylib.sum(values: { number }): number
	local sum = 0
	for _, v in values do
		sum += v
	end
	return sum
end

-- ---------------------------------------------------------------------------------------------------------------
-- Tables: arrays, ordered objects

local ARRAY = { __jsonarray = true }

--- An array (so an empty one encodes as `[]`).
function pylib.array(t: { any }?)
	return setmetatable(t or {}, ARRAY)
end

local ORDER = {}
ORDER.__index = ORDER

--- An object whose keys encode in the given order (Python's dict insertion order). Keys not listed follow sorted.
function pylib.ordered(t: { [string]: any }, keys: { string }?)
	local order = {}
	for _, k in keys or {} do
		table.insert(order, k)
	end
	return setmetatable(t, { __order = order })
end

local function isArray(t): boolean
	local mt = getmetatable(t)
	if mt == ARRAY then
		return true
	end
	if mt and mt.__order then
		return false
	end
	if next(t) == nil then
		return false
	end
	local n = 0
	for _ in t do
		n += 1
	end
	return #t == n
end

--- The keys of an object in dict order (decoded order, then the rest sorted).
function pylib.keys(t): { string }
	local result, seen = {}, {}
	local mt = getmetatable(t)
	if mt and mt.__order then
		for _, k in mt.__order do
			if t[k] ~= nil and not seen[k] then
				seen[k] = true
				table.insert(result, k)
			end
		end
	end
	local rest = {}
	for k in t do
		if not seen[k] then
			table.insert(rest, k)
		end
	end
	table.sort(rest)
	for _, k in rest do
		table.insert(result, k)
	end
	return result
end

--- Sorted keys.
function pylib.sortedKeys(t): { string }
	local result = {}
	for k in t do
		table.insert(result, k)
	end
	table.sort(result)
	return result
end

function pylib.contains(list: { any }, value: any): boolean
	return table.find(list, value) ~= nil
end

function pylib.deepcopy(v)
	if type(v) ~= "table" or isFloatBox(v) or v == pylib.null then
		return v
	end
	local out = {}
	for k, x in v do
		out[k] = pylib.deepcopy(x)
	end
	local mt = getmetatable(v)
	if mt then
		if mt.__order then
			setmetatable(out, { __order = table.clone(mt.__order) })
		else
			setmetatable(out, mt)
		end
	end
	return out
end

--- Python's `a == b` for decoded JSON values.
function pylib.equal(a, b): boolean
	-- JSON null is a sentinel compared by identity: it never equals `{}`
	if a == pylib.null or b == pylib.null then
		return rawequal(a, b)
	end
	if type(a) ~= type(b) then
		return false
	end
	if isFloatBox(a) then
		return isFloatBox(b) and a.value == b.value
	end
	if type(a) ~= "table" then
		return a == b
	end
	if isArray(a) ~= isArray(b) then
		return false
	end
	for k, v in a do
		if not pylib.equal(v, b[k]) then
			return false
		end
	end
	for k in b do
		if a[k] == nil then
			return false
		end
	end
	return true
end

-- ---------------------------------------------------------------------------------------------------------------
-- json

local ESCAPES = { ['"'] = '\\"', ["\\"] = "\\\\", ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t", ["\b"] = "\\b", ["\f"] = "\\f" }

local function encodeString(s: string, asciiOnly: boolean): string
	local out = {}
	local i, n = 1, #s
	while i <= n do
		local byte = string.byte(s, i)
		local c = string.char(byte)
		if ESCAPES[c] then
			table.insert(out, ESCAPES[c])
			i += 1
		elseif byte < 0x20 or byte == 0x7f and false then
			table.insert(out, string.format("\\u%04x", byte))
			i += 1
		elseif byte < 0x80 then
			table.insert(out, c)
			i += 1
		else
			local len = if byte >= 0xF0 then 4 elseif byte >= 0xE0 then 3 else 2
			local chunk = string.sub(s, i, i + len - 1)
			if asciiOnly then
				local ok, cp = pcall(utf8.codepoint, chunk)
				if ok then
					if cp >= 0x10000 then
						cp -= 0x10000
						table.insert(out, string.format("\\u%04x\\u%04x", 0xD800 + bit32.rshift(cp, 10), 0xDC00 + bit32.band(cp, 0x3FF)))
					else
						table.insert(out, string.format("\\u%04x", cp))
					end
				else
					table.insert(out, chunk)
				end
			else
				table.insert(out, chunk)
			end
			i += len
		end
	end
	return '"' .. table.concat(out) .. '"'
end

export type DumpOptions = { indent: number?, sortKeys: boolean?, compact: boolean?, asciiOnly: boolean? }

--- json.dumps: `indent`, `sortKeys`, `compact` (separators `(",", ":")`) and `asciiOnly` (Python's ensure_ascii,
--- default true; pass false for ensure_ascii=False).
function pylib.dumps(value, options: DumpOptions?): string
	local opts = options or {}
	local asciiOnly = opts.asciiOnly ~= false
	local indent = opts.indent
	local itemSep = if opts.compact then "," elseif indent then "," else ", "
	local keySep = if opts.compact then ":" else ": "
	local function encode(v, depth: number): string
		local kind = type(v)
		if v == nil or v == pylib.null then
			return "null"
		elseif kind == "boolean" then
			return if v then "true" else "false"
		elseif kind == "number" then
			if v ~= v then
				return "NaN"
			elseif v == math.huge then
				return "Infinity"
			elseif v == -math.huge then
				return "-Infinity"
			end
			return numberRepr(v)
		elseif kind == "string" then
			return encodeString(v, asciiOnly)
		elseif isFloatBox(v) then
			return floatRepr(v.value)
		elseif kind ~= "table" then
			error("not JSON serializable: " .. kind)
		end
		local parts = {}
		local open, close
		if isArray(v) then
			open, close = "[", "]"
			for i = 1, #v do
				table.insert(parts, encode(v[i], depth + 1))
			end
		else
			open, close = "{", "}"
			local keys = if opts.sortKeys then pylib.sortedKeys(v) else pylib.keys(v)
			for _, k in keys do
				table.insert(parts, encodeString(k, asciiOnly) .. keySep .. encode(v[k], depth + 1))
			end
		end
		if #parts == 0 then
			return open .. close
		end
		if indent then
			local pad = "\n" .. string.rep(" ", indent * (depth + 1))
			return open .. pad .. table.concat(parts, itemSep .. pad) .. "\n" .. string.rep(" ", indent * depth) .. close
		end
		return open .. table.concat(parts, itemSep) .. close
	end
	return encode(value, 0)
end

--- json.loads. Objects keep their key order (see `pylib.keys`); arrays are marked so empty ones re-encode as `[]`.
--- `null` decodes to `pylib.null`, which is nil-free so a key set to null survives; use `pylib.isNull`.
pylib.null = setmetatable({}, { __tostring = function() return "None" end })

function pylib.isNull(v): boolean
	return v == nil or v == pylib.null
end

function pylib.loads(text: string, keepNull: boolean?, numberLiteral: ((string) -> any)?)
	local pos = 1
	local function fail(message: string)
		error(`invalid JSON at {pos}: {message}`, 0)
	end
	local function skip()
		pos = string.find(text, "[^ \t\r\n]", pos) or #text + 1
	end
	local parseValue
	local function parseString(): string
		pos += 1
		local out = {}
		while true do
			local stop = string.find(text, '["\\]', pos)
			if not stop then
				fail("unterminated string")
			end
			table.insert(out, string.sub(text, pos, stop - 1))
			if string.sub(text, stop, stop) == '"' then
				pos = stop + 1
				break
			end
			local esc = string.sub(text, stop + 1, stop + 1)
			local map = { ['"'] = '"', ["\\"] = "\\", ["/"] = "/", b = "\b", f = "\f", n = "\n", r = "\r", t = "\t" }
			if map[esc] then
				table.insert(out, map[esc])
				pos = stop + 2
			elseif esc == "u" then
				local cp = tonumber(string.sub(text, stop + 2, stop + 5), 16)
				if not cp then
					fail("bad unicode escape")
				end
				pos = stop + 6
				if cp >= 0xD800 and cp < 0xDC00 and string.sub(text, pos, pos + 1) == "\\u" then
					local low = tonumber(string.sub(text, pos + 2, pos + 5), 16)
					if low and low >= 0xDC00 and low < 0xE000 then
						cp = 0x10000 + (cp - 0xD800) * 0x400 + (low - 0xDC00)
						pos += 6
					end
				end
				table.insert(out, utf8.char(cp))
			else
				fail("bad escape")
			end
		end
		return table.concat(out)
	end
	function parseValue()
		skip()
		local c = string.sub(text, pos, pos)
		if c == "{" then
			pos += 1
			local obj, order = {}, {}
			skip()
			if string.sub(text, pos, pos) == "}" then
				pos += 1
				return setmetatable(obj, { __order = order })
			end
			while true do
				skip()
				if string.sub(text, pos, pos) ~= '"' then
					fail("expected a key")
				end
				local key = parseString()
				skip()
				if string.sub(text, pos, pos) ~= ":" then
					fail("expected ':'")
				end
				pos += 1
				local value = parseValue()
				if obj[key] == nil then
					table.insert(order, key)
				end
				if value == nil then
					value = pylib.null
				end
				obj[key] = value
				skip()
				local d = string.sub(text, pos, pos)
				pos += 1
				if d == "}" then
					break
				elseif d ~= "," then
					fail("expected ',' or '}'")
				end
			end
			return setmetatable(obj, { __order = order })
		elseif c == "[" then
			pos += 1
			local arr = pylib.array({})
			skip()
			if string.sub(text, pos, pos) == "]" then
				pos += 1
				return arr
			end
			while true do
				local value = parseValue()
				if value == nil then
					value = pylib.null
				end
				table.insert(arr, value)
				skip()
				local d = string.sub(text, pos, pos)
				pos += 1
				if d == "]" then
					break
				elseif d ~= "," then
					fail("expected ',' or ']'")
				end
			end
			return arr
		elseif c == '"' then
			return parseString()
		elseif string.sub(text, pos, pos + 3) == "true" then
			pos += 4
			return true
		elseif string.sub(text, pos, pos + 4) == "false" then
			pos += 5
			return false
		elseif string.sub(text, pos, pos + 3) == "null" then
			pos += 4
			return pylib.null
		elseif string.sub(text, pos, pos + 2) == "NaN" then
			pos += 3
			return 0 / 0
		elseif string.sub(text, pos, pos + 7) == "Infinity" then
			pos += 8
			return math.huge
		elseif string.sub(text, pos, pos + 8) == "-Infinity" then
			pos += 9
			return -math.huge
		end
		local literal = string.match(text, "^-?%d+%.?%d*[eE]?[+-]?%d*", pos)
		if not literal or literal == "" then
			fail("unexpected character")
		end
		pos += #literal
		if numberLiteral then
			return numberLiteral(literal)
		end
		return tonumber(literal) :: number
	end
	local value = parseValue()
	skip()
	if pos <= #text then
		fail("extra data")
	end
	return value
end

--- Python's `d.get(k)`: nil for a missing key and for null.
function pylib.get(t, key)
	local v = t[key]
	if v == pylib.null then
		return nil
	end
	return v
end

-- ---------------------------------------------------------------------------------------------------------------
-- Files and paths

function pylib.exists(path: string): boolean
	return fs.exists(path)
end

function pylib.isDir(path: string): boolean
	return fs.exists(path) and fs.type(path) == "dir"
end

function pylib.isFile(path: string): boolean
	return fs.exists(path) and fs.type(path) == "file"
end

function pylib.read(path: string): string
	local handle = fs.open(path, "r")
	local data = fs.read(handle)
	fs.close(handle)
	return data
end

function pylib.write(path: string, data: string)
	local handle = fs.open(path, "w+")
	fs.write(handle, data)
	fs.close(handle)
end

function pylib.readJson(path: string)
	return pylib.loads(pylib.read(path))
end

--- Names in a directory, sorted.
function pylib.listdir(path: string): { string }
	local names = {}
	for _, entry in fs.listdir(path) do
		table.insert(names, entry.name)
	end
	table.sort(names)
	return names
end

function pylib.join(...: string): string
	local parts = { ... }
	local out = parts[1]
	for i = 2, #parts do
		local p = parts[i]
		if string.sub(p, 1, 1) == "/" then
			out = p
		elseif string.sub(out, -1) == "/" or out == "" then
			out ..= p
		else
			out ..= "/" .. p
		end
	end
	return out
end

function pylib.dirname(path: string): string
	local dir = string.match(path, "^(.*)/[^/]*$")
	if dir == nil then
		return ""
	elseif dir == "" then
		return "/"
	end
	return dir
end

function pylib.basename(path: string): string
	return string.match(path, "([^/]*)$") :: string
end

function pylib.stem(path: string): string
	local base = pylib.basename(path)
	return (string.gsub(base, "%.[^.]*$", ""))
end

--- Makes `path` absolute and removes `.`/`..` segments, as Path.resolve() does (symlinks are not followed).
function pylib.resolve(path: string): string
	if string.sub(path, 1, 1) ~= "/" then
		path = process.cwd() .. "/" .. path
	end
	local parts = {}
	for part in string.gmatch(path, "[^/]+") do
		if part == ".." then
			table.remove(parts)
		elseif part ~= "." then
			table.insert(parts, part)
		end
	end
	return "/" .. table.concat(parts, "/")
end

--- Parent directory `n` levels up of an absolute path (`HERE.parents[n]` is `parent(HERE, n + 1)`).
function pylib.parent(path: string, levels: number?): string
	for _ = 1, levels or 1 do
		path = pylib.dirname(path)
	end
	return path
end

function pylib.mkdirs(path: string)
	local current = if string.sub(path, 1, 1) == "/" then "" else "."
	for part in string.gmatch(path, "[^/]+") do
		current = current .. "/" .. part
		if not fs.exists(current) then
			fs.mkdir(current)
		end
	end
end

function pylib.remove(path: string)
	if fs.exists(path) then
		fs.remove(path)
	end
end

--- shutil.rmtree. `rm -rf`, which removes a symbolic link itself: a recursive delete written in Luau followed a link to a
--- folder into the folder it pointed at.
function pylib.rmtree(path: string)
	if path == "" or path == "/" then
		error("refusing to remove " .. path, 0)
	end
	local removed = pylib.run({ "rm", "-rf", path })
	if removed.code ~= 0 then
		error(`could not remove {path}: {removed.stderr}`, 0)
	end
end

--- Files under `root` (recursively), as paths relative to `root`, sorted.
function pylib.walk(root: string): { string }
	local found = {}
	local function visit(dir: string, rel: string)
		for _, name in pylib.listdir(dir) do
			local full = dir .. "/" .. name
			local r = if rel == "" then name else rel .. "/" .. name
			if fs.type(full) == "dir" then
				visit(full, r)
			else
				table.insert(found, r)
			end
		end
	end
	visit(root, "")
	return found
end

--- `*` glob of one directory level: names in `dir` matching the pattern ('*-fs.luau').
function pylib.glob(dir: string, pattern: string): { string }
	local lua = "^" .. string.gsub(string.gsub(pattern, "[%^%$%(%)%%%.%[%]%+%-%?]", "%%%0"), "%*", ".*") .. "$"
	local found = {}
	for _, name in pylib.listdir(dir) do
		if string.match(name, lua) then
			table.insert(found, name)
		end
	end
	return found
end

function pylib.copy(src: string, dest: string)
	fs.copy(src, dest)
end

--- A fresh directory under the system temp folder (tempfile.mkdtemp).
function pylib.mkdtemp(prefix: string?, dir: string?): string
	local base = dir or system.tmpdir()
	local name
	repeat
		name = string.format("%s/%s%x%x", base, prefix or "tmp", os.time(), math.random(0, 0xFFFFFF))
	until not fs.exists(name)
	fs.mkdir(name)
	return name
end

--- Runs `body(dir)` in a fresh temporary directory and removes it afterwards (TemporaryDirectory).
function pylib.withTempDir(body: (string) -> any, dir: string?)
	local path = pylib.mkdtemp("w50-", dir)
	local ok, result = pcall(body, path)
	pylib.rmtree(path)
	if not ok then
		error(result, 0)
	end
	return result
end

-- ---------------------------------------------------------------------------------------------------------------
-- Hashing

local function hex(buf: buffer): string
	local out = {}
	for i = 0, buffer.len(buf) - 1 do
		table.insert(out, string.format("%02x", buffer.readu8(buf, i)))
	end
	return table.concat(out)
end

function pylib.sha256(data: string): string
	return hex(crypto.digest(crypto.hash.sha256, data))
end

function pylib.sha1(data: string): string
	return hex(crypto.digest(crypto.hash.sha1, data))
end

function pylib.sha256File(path: string): string
	return pylib.sha256(pylib.read(path))
end

-- ---------------------------------------------------------------------------------------------------------------
-- Processes and time

--- Nanoseconds from a monotonic clock (time.perf_counter_ns).
function pylib.nowNs(): number
	return time.since(pylib.epoch) * 1e9
end
pylib.epoch = time.now()

export type RunResult = { code: number, stdout: string, stderr: string, wall_ns: number? }

--- subprocess.run(argv, capture_output=True): never raises on a non-zero exit. `env` is merged over the parent's
--- environment unless `replaceEnv`; `cwd` is honoured. A missing program raises.
--- `direct` skips the capture wrapper below (for wall-clock timing of a child whose output is small); the signal rule still holds.
function pylib.run(argv: { string }, options: { cwd: string?, env: { [string]: string }?, replaceEnv: boolean?, direct: boolean? }?): RunResult
	local opts = options or {}
	local env = nil
	if opts.env then
		if opts.replaceEnv then
			env = opts.env
		else
			env = table.clone(process.env)
			for k, v in opts.env do
				env[k] = v
			end
		end
	end
	if opts.direct then
		local started = pylib.nowNs()
		local result = process.run(argv, { cwd = opts.cwd, env = env or table.clone(process.env) })
		local wall = pylib.nowNs() - started
		local code = result.exitcode
		if code == 0 and (result :: any).signal and (result :: any).signal ~= 0 then
			code = 128 + (result :: any).signal
		end
		return { code = code, stdout = result.stdout, stderr = result.stderr, wall_ns = wall }
	end
	-- Lute's `process.run` can return before a large stdout is read to EOF, and reports a child killed by a signal as
	-- exit 0. So the child runs under `sh`, which writes both streams to files (read after it has exited) and returns
	-- 128 + the signal for a killed child.
	local scratch = pylib.mkdtemp("w50-run-")
	local wrapped = { "sh", "-c", 'out=$1; err=$2; shift 2; "$@" >"$out" 2>"$err"', "sh", scratch .. "/out", scratch .. "/err" }
	for _, a in argv do
		table.insert(wrapped, a)
	end
	local ok, result = pcall(process.run, wrapped, { cwd = opts.cwd, env = env or table.clone(process.env) })
	local stdout = if pylib.exists(scratch .. "/out") then pylib.read(scratch .. "/out") else ""
	local stderr = if pylib.exists(scratch .. "/err") then pylib.read(scratch .. "/err") else ""
	process.run({ "rm", "-rf", scratch })
	if not ok then
		error(result, 0)
	end
	local code = result.exitcode
	if code == 0 and (result :: any).signal and (result :: any).signal ~= 0 then
		code = 128 + (result :: any).signal
	end
	return { code = code, stdout = stdout, stderr = stderr }
end

--- subprocess.check_output(text=True).strip(): stdout, stripped; raises with stderr on a non-zero exit.
function pylib.output(argv: { string }, options: { cwd: string?, env: { [string]: string }? }?): string
	local result = pylib.run(argv, options)
	if result.code ~= 0 then
		error(`Command '{table.concat(argv, " ")}' returned non-zero exit status {result.code}.\n{result.stderr}`, 0)
	end
	return pylib.strip(result.stdout)
end

function pylib.strip(s: string): string
	return (string.gsub(string.gsub(s, "^%s+", ""), "%s+$", ""))
end

function pylib.splitlines(s: string): { string }
	local lines = {}
	for line in string.gmatch(s, "([^\r\n]*)\r?\n?") do
		table.insert(lines, line)
	end
	if lines[#lines] == "" then
		table.remove(lines)
	end
	return lines
end

function pylib.startsWith(s: string, prefix: string): boolean
	return string.sub(s, 1, #prefix) == prefix
end

function pylib.endsWith(s: string, suffix: string): boolean
	return suffix == "" or string.sub(s, -#suffix) == suffix
end

function pylib.split(s: string, sep: string): { string }
	local parts = {}
	local start = 1
	while true do
		local a, b = string.find(s, sep, start, true)
		if not a then
			table.insert(parts, string.sub(s, start))
			break
		end
		table.insert(parts, string.sub(s, start, a - 1))
		start = b + 1
	end
	return parts
end

--- Overrides for tests (mock.patch.dict(os.environ)): a string replaces the variable, `false` unsets it.
pylib.envPatch = {}

function pylib.env(name: string): string?
	local patched = pylib.envPatch[name]
	if patched ~= nil then
		return if patched == false then nil else patched
	end
	return process.env[name]
end

--- The command-line arguments after the script's path.
function pylib.argv(): { string }
	local args = {}
	for i = 2, #process.args do
		table.insert(args, process.args[i])
	end
	return args
end

--- `if __name__ == "__main__"`: true when the script Lute was started with is `name` (a file name, e.g. "paired.luau").
function pylib.isMain(name: string): boolean
	return process.args[1] ~= nil and pylib.basename(process.args[1]) == name
end

--- UTC `%Y-%m-%dT%H:%M:%SZ`.
function pylib.utcNow(): string
	return os.date("!%Y-%m-%dT%H:%M:%SZ") :: string
end

--- Prints to stderr (Lute has no stderr writer, so a child shell does it, as scripts/lute-tests.luau does).
function pylib.eprint(message: string)
	local ok = pcall(process.run, { "sh", "-c", 'printf "%s\\n" "$W50_MESSAGE" >&2' }, { stdio = "inherit", env = { W50_MESSAGE = message, PATH = process.env.PATH or "" } })
	if not ok then
		print(message)
	end
end

-- ---------------------------------------------------------------------------------------------------------------
-- argparse

export type Spec = {
	name: string, -- "--out" or "reference" (positional)
	kind: string?, -- "string" (default), "int", "float", "flag", "append"
	required: boolean?,
	choices: { string }?,
	default: any?,
	help: string?,
}

--- Parses `argv` for one (sub)command. Flags are `--name value` or `--name=value`; `--` ends the options. Returns the
--- values keyed by the name without dashes (hyphens become underscores). Raises `{usage = message}` on a bad line.
function pylib.parseArgs(argv: { string }, specs: { Spec }): { [string]: any }
	local values = {}
	local flags, positionals = {}, {}
	for _, spec in specs do
		local key = string.gsub(string.gsub(spec.name, "^%-%-", ""), "%-", "_")
		if string.sub(spec.name, 1, 2) == "--" then
			flags[spec.name] = spec
		else
			table.insert(positionals, spec)
		end
		if spec.kind == "append" then
			values[key] = spec.default or {}
		elseif spec.kind == "flag" then
			values[key] = false
		else
			values[key] = spec.default
		end
	end
	local function keyOf(spec: Spec): string
		return (string.gsub(string.gsub(spec.name, "^%-%-", ""), "%-", "_"))
	end
	local function convert(spec: Spec, text: string)
		if spec.kind == "int" then
			local n = tonumber(text)
			if not n or n ~= math.floor(n) then
				error({ usage = `argument {spec.name}: invalid int value: '{text}'` })
			end
			return n
		elseif spec.kind == "float" then
			local n = tonumber(text)
			if not n then
				error({ usage = `argument {spec.name}: invalid float value: '{text}'` })
			end
			return n
		end
		if spec.choices and not table.find(spec.choices, text) then
			error({ usage = `argument {spec.name}: invalid choice: '{text}' (choose from {table.concat(spec.choices, ", ")})` })
		end
		return text
	end
	local position, i = 1, 1
	local literal = false
	while i <= #argv do
		local arg = argv[i]
		if not literal and arg == "--" then
			literal = true
		elseif not literal and string.sub(arg, 1, 2) == "--" then
			local name, inline = string.match(arg, "^(%-%-[^=]+)=(.*)$")
			name = name or arg
			local spec = flags[name]
			if not spec then
				error({ usage = `unrecognized arguments: {arg}` })
			end
			if spec.kind == "flag" then
				values[keyOf(spec)] = true
			else
				local text = inline
				if text == nil then
					i += 1
					text = argv[i]
					if text == nil then
						error({ usage = `argument {name}: expected one argument` })
					end
				end
				if spec.kind == "append" then
					table.insert(values[keyOf(spec)], text)
				else
					values[keyOf(spec)] = convert(spec, text)
				end
			end
		else
			local spec = positionals[position]
			if not spec then
				error({ usage = `unrecognized arguments: {arg}` })
			end
			values[keyOf(spec)] = convert(spec, arg)
			position += 1
		end
		i += 1
	end
	for _, spec in specs do
		if spec.required and values[keyOf(spec)] == nil then
			error({ usage = `the following arguments are required: {spec.name}` })
		end
	end
	for index = position, #positionals do
		if positionals[index].required ~= false and values[keyOf(positionals[index])] == nil then
			error({ usage = `the following arguments are required: {positionals[index].name}` })
		end
	end
	return values
end

--- Runs `main(argv)` the way `raise SystemExit(main())` does: a usage error prints and exits 2, a returned number is the
--- exit code, a raised error prints as a traceback-free message and exits 1.
function pylib.exit(main: ({ string }) -> number?)
	local ok, result = xpcall(main, function(err)
		return err
	end, pylib.argv())
	if not ok then
		if type(result) == "table" and result.usage then
			pylib.eprint("usage error: " .. result.usage)
			process.exit(2)
		elseif type(result) == "table" and result.systemExit ~= nil then
			-- raise SystemExit(x): a string goes to stderr and exits 1, a number is the exit code
			if type(result.systemExit) == "string" then
				pylib.eprint(result.systemExit)
				process.exit(1)
			end
			process.exit(result.systemExit)
		end
		pylib.eprint("Traceback (most recent call last):\n" .. tostring(result))
		process.exit(1)
	end
	process.exit(result or 0)
end

return pylib

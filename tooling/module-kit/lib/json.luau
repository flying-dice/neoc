--!nonstrict
-- JSON for the kit, as Python's json module did it: `loads` keeps the order of an object's keys (a .luaurc's aliases
-- are reported in the order the file lists them) and refuses anything that is not JSON; `dumps(value, 2)` writes an
-- object's keys in the order they were given (the reports are read by people) and escapes non-ASCII as \uXXXX.
--
-- Luau tables carry no key order and no array/object distinction, so both are recorded on the side: `json.object(pairs)`
-- makes an object from `{ {key, value}, ... }` in that order, `json.array(list)` marks an array (an empty one reads as
-- `[]`, not `{}`), and what `loads` returns is already marked. A table that is neither is an array when it is a
-- sequence and a non-empty one, otherwise an object with its keys sorted.

local json = {}

json.null = setmetatable({}, { __tostring = function() return "null" end })

local orders = setmetatable({}, { __mode = "k" }) -- object table -> its keys, in order
local arrays = setmetatable({}, { __mode = "k" }) -- tables marked as arrays

local function fail(message: string)
	error({ kind = "ValueError", message = message })
end

--- An object with its keys in the order of `pairsList` (`{ {"a", 1}, {"b", 2} }`).
function json.object(pairsList)
	local object = {}
	local keys = {}
	for _, pair in pairsList do
		local key, value = pair[1], pair[2]
		if object[key] == nil then
			table.insert(keys, key)
		end
		object[key] = value
	end
	orders[object] = keys
	return object
end

--- Marks `list` as a JSON array and returns it.
function json.array(list)
	arrays[list] = true
	return list
end

--- Whether `value` is a JSON object / array as `loads` or the constructors made it.
function json.is_object(value): boolean
	return type(value) == "table" and orders[value] ~= nil
end

function json.is_array(value): boolean
	return type(value) == "table" and arrays[value] == true
end

--- The keys of an object: in file or construction order when it has one, else sorted.
function json.keys(object)
	local recorded = orders[object]
	if recorded then
		local live = {}
		for _, key in recorded do
			if object[key] ~= nil then
				table.insert(live, key)
			end
		end
		-- a key added after construction goes last, sorted
		local extra = {}
		for key in object do
			if not table.find(recorded, key) then
				table.insert(extra, key)
			end
		end
		table.sort(extra)
		for _, key in extra do
			table.insert(live, key)
		end
		return live
	end
	local keys = {}
	for key in object do
		table.insert(keys, key)
	end
	table.sort(keys, function(a, b)
		return tostring(a) < tostring(b)
	end)
	return keys
end

-- ------------------------------------------------------------------------------------------------------ parsing

local function skip(state)
	local s, i = state.s, state.i
	while true do
		local b = string.byte(s, i)
		if b == 32 or b == 9 or b == 10 or b == 13 then
			i += 1
		else
			break
		end
	end
	state.i = i
end

local parseValue

local ESCAPES = { ['"'] = '"', ["\\"] = "\\", ["/"] = "/", b = "\b", f = "\f", n = "\n", r = "\r", t = "\t" }

local function parseString(state)
	local s = state.s
	local i = state.i + 1
	local parts = {}
	while true do
		local stop = string.find(s, '["\\%c]', i)
		if stop == nil then
			fail("Unterminated string starting at " .. (state.i - 1))
		end
		table.insert(parts, string.sub(s, i, stop - 1))
		local c = string.sub(s, stop, stop)
		if c == '"' then
			state.i = stop + 1
			return table.concat(parts)
		elseif c == "\\" then
			local e = string.sub(s, stop + 1, stop + 1)
			if e == "u" then
				local hex = string.match(s, "^%x%x%x%x", stop + 2)
				if not hex then
					fail("Invalid \\uXXXX escape at " .. stop)
				end
				local code = tonumber(hex, 16)
				i = stop + 6
				if code >= 0xD800 and code <= 0xDBFF then
					local low = string.match(s, "^\\u(%x%x%x%x)", i)
					local lowCode = low and tonumber(low, 16)
					if lowCode and lowCode >= 0xDC00 and lowCode <= 0xDFFF then
						code = 0x10000 + (code - 0xD800) * 0x400 + (lowCode - 0xDC00)
						i += 6
					end
				end
				if code >= 0xD800 and code <= 0xDFFF then
					table.insert(parts, "\u{FFFD}")
				else
					table.insert(parts, utf8.char(code))
				end
			elseif ESCAPES[e] then
				table.insert(parts, ESCAPES[e])
				i = stop + 2
			else
				fail("Invalid \\escape at " .. stop)
			end
		else
			fail("Invalid control character at " .. stop)
		end
	end
end

local function parseNumber(state)
	local s = state.s
	local text = string.match(s, "^-?%d+%.?%d*[eE]?[+-]?%d*", state.i)
	-- a JSON number: -?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?
	local whole = string.match(s, "^-?0", state.i) or string.match(s, "^-?[1-9]%d*", state.i)
	if not whole then
		fail("Expecting value at " .. state.i)
	end
	local at = state.i + #whole
	local fraction = string.match(s, "^%.%d+", at)
	if fraction then
		at += #fraction
	end
	local exponent = string.match(s, "^[eE][+-]?%d+", at)
	if exponent then
		at += #exponent
	end
	text = string.sub(s, state.i, at - 1)
	state.i = at
	return tonumber(text)
end

parseValue = function(state)
	skip(state)
	local s, i = state.s, state.i
	local c = string.sub(s, i, i)
	if c == "{" then
		state.i += 1
		local object = {}
		local keys = {}
		skip(state)
		if string.sub(s, state.i, state.i) == "}" then
			state.i += 1
			orders[object] = keys
			return object
		end
		while true do
			skip(state)
			if string.sub(s, state.i, state.i) ~= '"' then
				fail("Expecting property name enclosed in double quotes at " .. state.i)
			end
			local key = parseString(state)
			skip(state)
			if string.sub(s, state.i, state.i) ~= ":" then
				fail("Expecting ':' delimiter at " .. state.i)
			end
			state.i += 1
			local value = parseValue(state)
			if object[key] == nil then
				table.insert(keys, key)
			end
			object[key] = value
			skip(state)
			local d = string.sub(s, state.i, state.i)
			state.i += 1
			if d == "}" then
				break
			elseif d ~= "," then
				fail("Expecting ',' delimiter at " .. (state.i - 1))
			end
		end
		orders[object] = keys
		return object
	elseif c == "[" then
		state.i += 1
		local list = {}
		arrays[list] = true
		skip(state)
		if string.sub(s, state.i, state.i) == "]" then
			state.i += 1
			return list
		end
		while true do
			table.insert(list, parseValue(state))
			skip(state)
			local d = string.sub(s, state.i, state.i)
			state.i += 1
			if d == "]" then
				break
			elseif d ~= "," then
				fail("Expecting ',' delimiter at " .. (state.i - 1))
			end
		end
		return list
	elseif c == '"' then
		return parseString(state)
	elseif string.sub(s, i, i + 3) == "true" then
		state.i += 4
		return true
	elseif string.sub(s, i, i + 4) == "false" then
		state.i += 5
		return false
	elseif string.sub(s, i, i + 3) == "null" then
		state.i += 4
		return json.null
	end
	return parseNumber(state)
end

--- Parses `text` as JSON; raises `{ kind = "ValueError", message }` when it is not (trailing text included).
function json.loads(text: string)
	local state = { s = text, i = 1 }
	local value = parseValue(state)
	skip(state)
	if state.i <= #text then
		fail("Extra data at " .. state.i)
	end
	return value
end

-- ----------------------------------------------------------------------------------------------------- writing

local function escapeString(text: string): string
	local out = { '"' }
	local ok = utf8.len(text)
	if not ok then
		text = string.gsub(text, "[\128-\255]", "?")
	end
	for _, code in utf8.codes(text) do
		if code == 34 then
			table.insert(out, '\\"')
		elseif code == 92 then
			table.insert(out, "\\\\")
		elseif code == 10 then
			table.insert(out, "\\n")
		elseif code == 13 then
			table.insert(out, "\\r")
		elseif code == 9 then
			table.insert(out, "\\t")
		elseif code == 8 then
			table.insert(out, "\\b")
		elseif code == 12 then
			table.insert(out, "\\f")
		elseif code < 32 or (code > 126 and code < 0x10000) then
			table.insert(out, string.format("\\u%04x", code))
		elseif code >= 0x10000 then
			local v = code - 0x10000
			table.insert(out, string.format("\\u%04x\\u%04x", 0xD800 + bit32.rshift(v, 10), 0xDC00 + bit32.band(v, 0x3FF)))
		else
			table.insert(out, utf8.char(code))
		end
	end
	table.insert(out, '"')
	return table.concat(out)
end

local function number(n: number): string
	if n ~= n or n == math.huge or n == -math.huge then
		error({ kind = "ValueError", message = "Out of range float values are not JSON compliant" })
	end
	if n == math.floor(n) and math.abs(n) < 1e15 then
		return string.format("%d", n)
	end
	for precision = 15, 17 do
		local text = string.format("%." .. precision .. "g", n)
		if tonumber(text) == n then
			return text
		end
	end
	return string.format("%.17g", n)
end

local function isArray(value): boolean
	if arrays[value] then
		return true
	end
	if orders[value] then
		return false
	end
	local n = 0
	for _ in value do
		n += 1
	end
	return n > 0 and n == #value
end

local function write(value, indent: number?, level: number, out)
	local kind = type(value)
	if value == nil or value == json.null then
		table.insert(out, "null")
	elseif kind == "boolean" then
		table.insert(out, if value then "true" else "false")
	elseif kind == "number" then
		table.insert(out, number(value))
	elseif kind == "string" then
		table.insert(out, escapeString(value))
	elseif kind == "table" then
		local pad = indent and ("\n" .. string.rep(" ", indent * (level + 1))) or ""
		local close = indent and ("\n" .. string.rep(" ", indent * level)) or ""
		local separator = indent and "," or ", "
		if isArray(value) then
			if #value == 0 then
				table.insert(out, "[]")
				return
			end
			table.insert(out, "[")
			for index, item in value do
				table.insert(out, (index > 1 and separator or "") .. pad)
				write(item, indent, level + 1, out)
			end
			table.insert(out, close .. "]")
		else
			local keys = json.keys(value)
			if #keys == 0 then
				table.insert(out, "{}")
				return
			end
			table.insert(out, "{")
			for index, key in keys do
				table.insert(out, (index > 1 and separator or "") .. pad)
				table.insert(out, escapeString(tostring(key)) .. ": ")
				write(value[key], indent, level + 1, out)
			end
			table.insert(out, close .. "}")
		end
	else
		error({ kind = "TypeError", message = "Object of type " .. kind .. " is not JSON serializable" })
	end
end

--- Python's json.dumps(value, indent=indent): `indent` nil writes one line (`", "` and `": "` separators).
function json.dumps(value, indent: number?): string
	local out = {}
	write(value, indent, 0, out)
	return table.concat(out)
end

return json

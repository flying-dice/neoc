--!nonstrict
-- A TOML reader for the kit (Python's tomllib did it): kit.toml, Cargo.toml and Cargo.lock. Tables, arrays of tables,
-- dotted and quoted keys, inline tables, arrays, basic and literal strings (multi-line too), integers, floats,
-- booleans; a date or time is kept as its text. `loads` raises `{ kind = "TOMLDecodeError", message }` on anything else.
-- An array is a Luau sequence, a table a Luau table; an empty array and an empty table are both `{}`.

local toml = {}

local arrays = setmetatable({}, { __mode = "k" })

--- Whether `value` is an array (an empty `[]` or an array of tables), as against a table (`[name]`, `{}`).
function toml.is_array(value): boolean
	return type(value) == "table" and arrays[value] == true
end

local function fail(state, message: string)
	local line = 1
	for _ in string.gmatch(string.sub(state.s, 1, state.i - 1), "\n") do
		line += 1
	end
	error({ kind = "TOMLDecodeError", message = message .. " (at line " .. line .. ")" })
end

local function skipSpace(state)
	local _, e = string.find(state.s, "^[ \t]*", state.i)
	state.i = e + 1
end

local function skipComment(state)
	if string.sub(state.s, state.i, state.i) == "#" then
		local e = string.find(state.s, "\n", state.i, true)
		state.i = e or #state.s + 1
	end
end

-- space, comments and newlines (inside an array)
local function skipAll(state)
	while true do
		skipSpace(state)
		local c = string.sub(state.s, state.i, state.i)
		if c == "#" then
			skipComment(state)
		elseif c == "\n" or c == "\r" then
			state.i += 1
		else
			return
		end
	end
end

local ESCAPES = { b = "\b", t = "\t", n = "\n", f = "\f", r = "\r", ['"'] = '"', ["\\"] = "\\" }

local function unicode(state, digits: number)
	local hex = string.match(state.s, "^%x+", state.i)
	if not hex or #hex < digits then
		fail(state, "invalid unicode escape")
	end
	hex = string.sub(hex, 1, digits)
	state.i += digits
	local ok, text = pcall(utf8.char, tonumber(hex, 16))
	if not ok then
		fail(state, "invalid unicode escape")
	end
	return text
end

local function basicString(state, multiline: boolean)
	local s = state.s
	local parts = {}
	while true do
		local c = string.sub(s, state.i, state.i)
		if c == "" then
			fail(state, "unterminated string")
		elseif c == '"' then
			if multiline then
				if string.sub(s, state.i, state.i + 2) == '"""' then
					-- up to two extra quotes belong to the string
					local extra = string.match(s, '^"+', state.i + 3) or ""
					state.i += 3 + math.min(#extra, 2)
					table.insert(parts, string.rep('"', math.min(#extra, 2)))
					return table.concat(parts)
				end
				table.insert(parts, c)
				state.i += 1
			else
				state.i += 1
				return table.concat(parts)
			end
		elseif c == "\\" then
			local e = string.sub(s, state.i + 1, state.i + 1)
			state.i += 2
			if ESCAPES[e] then
				table.insert(parts, ESCAPES[e])
			elseif e == "u" then
				table.insert(parts, unicode(state, 4))
			elseif e == "U" then
				table.insert(parts, unicode(state, 8))
			elseif multiline and (e == "\n" or e == " " or e == "\t" or e == "\r") then
				local _, stop = string.find(s, "^[ \t\r\n]*", state.i - 1)
				state.i = stop + 1
			else
				fail(state, "invalid escape")
			end
		elseif c == "\n" and not multiline then
			fail(state, "newline in a basic string")
		else
			local stop = string.find(s, '["\\\n]', state.i + 1) or #s + 1
			table.insert(parts, string.sub(s, state.i, stop - 1))
			state.i = stop
		end
	end
end

local function literalString(state, multiline: boolean)
	local s = state.s
	if multiline then
		local stop = string.find(s, "'''", state.i, true)
		if not stop then
			fail(state, "unterminated string")
		end
		local extra = string.match(s, "^'+", stop + 3) or ""
		local text = string.sub(s, state.i, stop - 1) .. string.rep("'", math.min(#extra, 2))
		state.i = stop + 3 + math.min(#extra, 2)
		return text
	end
	local stop = string.find(s, "['\n]", state.i)
	if not stop or string.sub(s, stop, stop) ~= "'" then
		fail(state, "unterminated string")
	end
	local text = string.sub(s, state.i, stop - 1)
	state.i = stop + 1
	return text
end

local function parseString(state)
	local s = state.s
	local quote = string.sub(s, state.i, state.i)
	if string.sub(s, state.i, state.i + 2) == quote:rep(3) then
		state.i += 3
		if string.sub(s, state.i, state.i) == "\n" then
			state.i += 1
		elseif string.sub(s, state.i, state.i + 1) == "\r\n" then
			state.i += 2
		end
		return if quote == '"' then basicString(state, true) else literalString(state, true)
	end
	state.i += 1
	return if quote == '"' then basicString(state, false) else literalString(state, false)
end

local function parseKey(state)
	local keys = {}
	while true do
		skipSpace(state)
		local c = string.sub(state.s, state.i, state.i)
		if c == '"' or c == "'" then
			table.insert(keys, parseString(state))
		else
			local bare = string.match(state.s, "^[A-Za-z0-9_-]+", state.i)
			if not bare then
				fail(state, "invalid key")
			end
			state.i += #bare
			table.insert(keys, bare)
		end
		skipSpace(state)
		if string.sub(state.s, state.i, state.i) == "." then
			state.i += 1
		else
			return keys
		end
	end
end

local parseValue

local function parseArray(state)
	state.i += 1
	local list = {}
	arrays[list] = true
	while true do
		skipAll(state)
		local c = string.sub(state.s, state.i, state.i)
		if c == "]" then
			state.i += 1
			return list
		elseif c == "" then
			fail(state, "unterminated array")
		end
		table.insert(list, parseValue(state))
		skipAll(state)
		local d = string.sub(state.s, state.i, state.i)
		if d == "," then
			state.i += 1
		elseif d ~= "]" then
			fail(state, "expected , or ] in an array")
		end
	end
end

local function descend(state, root, keys, create)
	local node = root
	for _, key in keys do
		local nextNode = node[key]
		if nextNode == nil then
			nextNode = {}
			node[key] = nextNode
		elseif type(nextNode) ~= "table" then
			fail(state, "key " .. key .. " is not a table")
		end
		-- an array of tables: the last one
		if #nextNode > 0 and type(nextNode[#nextNode]) == "table" then
			nextNode = nextNode[#nextNode]
		end
		node = nextNode
	end
	return node
end

local function setKeyValue(state, table_, keys, value)
	local node = table_
	for index = 1, #keys - 1 do
		local nextNode = node[keys[index]]
		if nextNode == nil then
			nextNode = {}
			node[keys[index]] = nextNode
		elseif type(nextNode) ~= "table" then
			fail(state, "key " .. keys[index] .. " is not a table")
		end
		node = nextNode
	end
	local last = keys[#keys]
	if node[last] ~= nil then
		fail(state, "duplicate key " .. last)
	end
	node[last] = value
end

local function parseInline(state)
	state.i += 1
	local result = {}
	skipAll(state)
	if string.sub(state.s, state.i, state.i) == "}" then
		state.i += 1
		return result
	end
	while true do
		skipAll(state)
		local keys = parseKey(state)
		skipSpace(state)
		if string.sub(state.s, state.i, state.i) ~= "=" then
			fail(state, "expected = in an inline table")
		end
		state.i += 1
		setKeyValue(state, result, keys, parseValue(state))
		skipAll(state)
		local d = string.sub(state.s, state.i, state.i)
		state.i += 1
		if d == "}" then
			return result
		elseif d ~= "," then
			fail(state, "expected , or } in an inline table")
		end
	end
end

parseValue = function(state)
	skipSpace(state)
	local s, i = state.s, state.i
	local c = string.sub(s, i, i)
	if c == '"' or c == "'" then
		return parseString(state)
	elseif c == "[" then
		return parseArray(state)
	elseif c == "{" then
		return parseInline(state)
	elseif string.sub(s, i, i + 3) == "true" then
		state.i += 4
		return true
	elseif string.sub(s, i, i + 4) == "false" then
		state.i += 5
		return false
	end
	local word = string.match(s, "^[^%s,%]}#]+", i)
	if not word then
		fail(state, "expected a value")
	end
	state.i += #word
	local clean = string.gsub(word, "_", "")
	if string.match(clean, "^[+-]?0x%x+$") then
		local sign, digits = string.match(clean, "^([+-]?)0x(%x+)$")
		return (if sign == "-" then -1 else 1) * tonumber(digits, 16)
	elseif string.match(clean, "^0o[0-7]+$") then
		return tonumber(string.sub(clean, 3), 8)
	elseif string.match(clean, "^0b[01]+$") then
		return tonumber(string.sub(clean, 3), 2)
	elseif string.match(clean, "^[+-]?%d+$") then
		return tonumber(clean)
	elseif string.match(clean, "^[+-]?%d+%.%d+$") or string.match(clean, "^[+-]?%d+[eE][+-]?%d+$") or string.match(clean, "^[+-]?%d+%.%d+[eE][+-]?%d+$") then
		return tonumber(clean)
	elseif clean == "inf" or clean == "+inf" then
		return math.huge
	elseif clean == "-inf" then
		return -math.huge
	elseif clean == "nan" or clean == "+nan" or clean == "-nan" then
		return 0 / 0
	elseif string.match(word, "^%d%d%d%d%-%d%d%-%d%d") or string.match(word, "^%d%d:%d%d:%d%d") then
		-- a date or time: kept as text (a date-time's space-separated time is read as another word, so rejoined here)
		local extra = string.match(s, "^ %d%d:%d%d:%d%d[%.%d]*[Zz+-]?[%d:]*", state.i)
		if extra and string.match(word, "^%d%d%d%d%-%d%d%-%d%d$") then
			state.i += #extra
			return word .. extra
		end
		return word
	end
	fail(state, "invalid value " .. word)
end

--- Parses TOML text into Luau tables.
function toml.loads(text: string)
	local state = { s = text, i = 1 }
	if string.sub(text, 1, 3) == "\239\187\191" then
		state.i = 4
	end
	local root = {}
	local current = root
	while true do
		skipAll(state)
		local s, i = state.s, state.i
		if i > #s then
			break
		end
		local c = string.sub(s, i, i)
		if c == "[" then
			local isArray = string.sub(s, i + 1, i + 1) == "["
			state.i += if isArray then 2 else 1
			local keys = parseKey(state)
			skipSpace(state)
			local closer = if isArray then "]]" else "]"
			if string.sub(s, state.i, state.i + #closer - 1) ~= closer then
				fail(state, "expected " .. closer)
			end
			state.i += #closer
			if isArray then
				local parent = descend(state, root, { table.unpack(keys, 1, #keys - 1) }, true)
				local last = keys[#keys]
				local list = parent[last]
				if list == nil then
					list = {}
					arrays[list] = true
					parent[last] = list
				elseif type(list) ~= "table" then
					fail(state, "key " .. last .. " is not an array of tables")
				end
				current = {}
				table.insert(list, current)
			else
				current = descend(state, root, keys, true)
			end
		else
			local keys = parseKey(state)
			skipSpace(state)
			if string.sub(s, state.i, state.i) ~= "=" then
				fail(state, "expected = after a key")
			end
			state.i += 1
			setKeyValue(state, current, keys, parseValue(state))
		end
		skipSpace(state)
		skipComment(state)
		local e = string.sub(s, state.i, state.i)
		if e ~= "\n" and e ~= "\r" and e ~= "" then
			fail(state, "expected a newline after a value")
		end
	end
	return root
end

return toml

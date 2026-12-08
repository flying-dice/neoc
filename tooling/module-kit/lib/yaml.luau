--!nonstrict
-- A reader for the YAML a GitHub workflow is written in (what python3-yaml's safe_load gave the Python kit):
-- block mappings and sequences, plain, single- and double-quoted scalars, block scalars (| and >), flow sequences and
-- mappings on one line, comments. Anchors, tags, multi-document files and multi-line plain scalars are not read:
-- `loads` raises `{ kind = "YAMLError", message }` on them, and the kit reports the file as one that does not parse.
-- A mapping is a Luau table that `yaml.is_map` knows; a sequence is a Luau sequence; null is nil.
-- Unlike YAML 1.1, a bare `on` key stays the string "on" (the kit reads the workflow's triggers by that name).

local yaml = {}

local maps = setmetatable({}, { __mode = "k" })
local present = setmetatable({}, { __mode = "k" }) -- map -> { key = true } for every key, null-valued or not

--- Whether the mapping has `key`, even when its value is null (`pull_request:` with nothing after it).
function yaml.has(map, key: string): boolean
	return present[map] ~= nil and present[map][key] == true
end

function yaml.is_map(value): boolean
	return type(value) == "table" and maps[value] == true
end

local function newMap()
	local map = {}
	maps[map] = true
	present[map] = {}
	return map
end

local function fail(message: string, line: number?)
	error({ kind = "YAMLError", message = message .. (if line then " (line " .. line .. ")" else "") })
end

-- Removes a trailing comment (a # after white space, outside quotes).
local function stripComment(text: string): string
	local quote = nil
	local i = 1
	while i <= #text do
		local c = string.sub(text, i, i)
		if quote then
			if c == "\\" and quote == '"' then
				i += 1
			elseif c == quote then
				quote = nil
			end
		elseif c == '"' or c == "'" then
			local before = string.sub(text, i - 1, i - 1)
			if i == 1 or before == " " or before == "[" or before == "{" or before == "," or before == ":" then
				quote = c
			end
		elseif c == "#" and (i == 1 or string.match(string.sub(text, i - 1, i - 1), "%s")) then
			return (string.gsub(string.sub(text, 1, i - 1), "%s+$", ""))
		end
		i += 1
	end
	return (string.gsub(text, "%s+$", ""))
end

local DOUBLE = { n = "\n", t = "\t", r = "\r", ['"'] = '"', ["\\"] = "\\", ["/"] = "/", ["0"] = "\0", b = "\b", f = "\f", e = "\27", [" "] = " " }

local function quoted(text: string, line: number)
	local quote = string.sub(text, 1, 1)
	if string.sub(text, -1) ~= quote or #text < 2 then
		fail("unterminated quoted scalar", line)
	end
	local body = string.sub(text, 2, -2)
	if quote == "'" then
		return (string.gsub(body, "''", "'"))
	end
	return (string.gsub(body, "\\(.)", function(c)
		return DOUBLE[c] or c
	end))
end

local function scalar(text: string, line: number)
	local c = string.sub(text, 1, 1)
	if c == '"' or c == "'" then
		return quoted(text, line)
	elseif text == "" or text == "~" or text == "null" then
		return nil
	elseif text == "true" then
		return true
	elseif text == "false" then
		return false
	elseif string.match(text, "^[+-]?%d+$") then
		return tonumber(text)
	elseif string.match(text, "^[+-]?%d*%.%d+$") then
		return tonumber(text)
	elseif c == "&" or c == "*" or c == "!" then
		fail("anchors, aliases and tags are not read", line)
	end
	return text
end

-- splits a flow collection's body on top-level commas
local function flowItems(body: string)
	local items = {}
	local depth = 0
	local quote = nil
	local start = 1
	for i = 1, #body do
		local c = string.sub(body, i, i)
		if quote then
			if c == quote then
				quote = nil
			end
		elseif c == '"' or c == "'" then
			quote = c
		elseif c == "[" or c == "{" then
			depth += 1
		elseif c == "]" or c == "}" then
			depth -= 1
		elseif c == "," and depth == 0 then
			table.insert(items, string.sub(body, start, i - 1))
			start = i + 1
		end
	end
	local last = string.sub(body, start)
	if string.match(last, "%S") then
		table.insert(items, last)
	end
	return items
end

local flow

local function flowValue(text: string, line: number)
	text = string.gsub(string.gsub(text, "^%s+", ""), "%s+$", "")
	local c = string.sub(text, 1, 1)
	if c == "[" or c == "{" then
		return flow(text, line)
	end
	return scalar(text, line)
end

-- the position of the `:` that ends a key (outside quotes, followed by a space or the end), or nil
local function keyColon(text: string): number?
	local quote = nil
	for i = 1, #text do
		local c = string.sub(text, i, i)
		if quote then
			if c == quote then
				quote = nil
			end
		elseif (c == '"' or c == "'") and i == 1 then
			quote = c
		elseif c == ":" then
			local after = string.sub(text, i + 1, i + 1)
			if after == "" or after == " " then
				return i
			end
		end
	end
	return nil
end

flow = function(text: string, line: number)
	local open, close = string.sub(text, 1, 1), string.sub(text, -1)
	if open == "[" and close == "]" then
		local list = {}
		for _, item in flowItems(string.sub(text, 2, -2)) do
			table.insert(list, flowValue(item, line))
		end
		return list
	elseif open == "{" and close == "}" then
		local map = newMap()
		for _, item in flowItems(string.sub(text, 2, -2)) do
			local colon = keyColon(item)
			if not colon then
				fail("a flow mapping entry has no value", line)
			end
			local key = flowValue(string.sub(item, 1, colon - 1), line)
			map[tostring(key)] = flowValue(string.sub(item, colon + 1), line)
			present[map][tostring(key)] = true
		end
		return map
	end
	fail("a flow collection is not closed on its line", line)
end

local function parseLines(lines)
	local pos = 1

	local function skipBlank()
		while lines[pos] and lines[pos].text == "" do
			pos += 1
		end
	end

	-- a block scalar's text: the lines indented deeper than `parent`
	local function blockScalar(header: string, parent: number)
		local style = string.sub(header, 1, 1)
		local chomp = string.match(header, "[+-]")
		local collected = {}
		local indent = nil
		while lines[pos] do
			local entry = lines[pos]
			if entry.raw == "" or string.match(entry.raw, "^%s*$") then
				table.insert(collected, "")
				pos += 1
			elseif entry.indent > parent then
				indent = indent or entry.indent
				table.insert(collected, string.sub(entry.raw, indent + 1))
				pos += 1
			else
				break
			end
		end
		while #collected > 0 and collected[#collected] == "" do
			table.remove(collected)
		end
		local text
		if style == "|" then
			text = table.concat(collected, "\n")
		else
			text = table.concat(collected, " ")
		end
		if chomp ~= "-" then
			text ..= "\n"
		end
		return text
	end

	local parseBlock

	local function value(text: string, indent: number, line: number)
		local c = string.sub(text, 1, 1)
		if text == "" then
			skipBlank()
			local nextLine = lines[pos]
			if nextLine and (nextLine.indent > indent or (nextLine.indent == indent and string.sub(nextLine.text, 1, 2) == "- ")) then
				return parseBlock(nextLine.indent)
			end
			return nil
		elseif c == "|" or c == ">" then
			return blockScalar(text, indent)
		elseif c == "[" or c == "{" then
			return flow(text, line)
		end
		return scalar(text, line)
	end

	parseBlock = function(indent: number)
		skipBlank()
		local first = lines[pos]
		if first == nil then
			return nil
		end
		if string.sub(first.text, 1, 2) == "- " or first.text == "-" then
			local list = {}
			while true do
				skipBlank()
				local entry = lines[pos]
				if not entry or entry.indent ~= indent or not (string.sub(entry.text, 1, 2) == "- " or entry.text == "-") then
					break
				end
				local rest = string.gsub(string.sub(entry.text, 2), "^%s+", "")
				if rest == "" then
					pos += 1
					table.insert(list, value("", indent, entry.line))
				elseif keyColon(rest) and string.sub(rest, 1, 1) ~= "[" and string.sub(rest, 1, 1) ~= "{" then
					-- "- key: value": the entry is a mapping whose first line is this one, indented past the dash
					local offset = #entry.text - #rest
					entry.indent += offset
					entry.text = rest
					table.insert(list, parseBlock(entry.indent))
				else
					pos += 1
					table.insert(list, value(rest, indent, entry.line))
				end
			end
			return list
		end
		local map = newMap()
		while true do
			skipBlank()
			local entry = lines[pos]
			if not entry or entry.indent ~= indent then
				break
			end
			if string.sub(entry.text, 1, 2) == "- " then
				break
			end
			local colon = keyColon(entry.text)
			if not colon then
				fail("expected a `key: value` line", entry.line)
			end
			local key = scalar(string.gsub(string.sub(entry.text, 1, colon - 1), "%s+$", ""), entry.line)
			local rest = string.gsub(string.sub(entry.text, colon + 1), "^%s+", "")
			pos += 1
			map[tostring(key)] = value(rest, indent, entry.line)
			present[map][tostring(key)] = true
		end
		return map
	end

	skipBlank()
	if not lines[pos] then
		return nil
	end
	local result = parseBlock(lines[pos].indent)
	skipBlank()
	if lines[pos] then
		fail("unexpected content", lines[pos].line)
	end
	return result
end

-- the bracket depth of a line's text outside quotes ([ and { open, ] and } close)
local function flowDepth(text: string): number
	local depth = 0
	local quote = nil
	local i = 1
	while i <= #text do
		local c = string.sub(text, i, i)
		if quote then
			if c == "\\" and quote == '"' then
				i += 1
			elseif c == quote then
				quote = nil
			end
		elseif c == '"' or c == "'" then
			local before = string.sub(text, i - 1, i - 1)
			if i == 1 or before == " " or before == "[" or before == "{" or before == "," or before == ":" then
				quote = c
			end
		elseif c == "[" or c == "{" then
			depth += 1
		elseif c == "]" or c == "}" then
			depth -= 1
		end
		i += 1
	end
	return depth
end

-- whether a line's value (after `- ` entries and a `key:`) begins a flow collection
local function startsFlow(text: string): boolean
	local rest = text
	while string.sub(rest, 1, 2) == "- " do
		rest = string.gsub(string.sub(rest, 3), "^%s+", "")
	end
	local first = string.sub(rest, 1, 1)
	if first == "[" or first == "{" then
		return true
	end
	local at = keyColon(rest)
	if not at then
		return false
	end
	local value = string.gsub(string.sub(rest, at + 1), "^%s+", "")
	first = string.sub(value, 1, 1)
	return first == "[" or first == "{"
end

--- Parses one YAML document.
function yaml.loads(text: string)
	if string.find(text, "\t", 1, true) and string.match(text, "\n\t") then
		fail("a tab indents a line")
	end
	local raws = {}
	for raw in string.gmatch(text .. "\n", "(.-)\r?\n") do
		table.insert(raws, raw)
	end
	local lines = {}
	local index = 0
	while index < #raws do
		index += 1
		local number = index
		local raw = raws[index]
		local indent = #string.match(raw, "^ *")
		local stripped = stripComment(string.sub(raw, indent + 1))
		if stripped == "---" and number == 1 then
			stripped = ""
		end
		if stripped == "---" or stripped == "..." then
			fail("more than one document", number)
		end
		-- a flow sequence or mapping may run over several lines (`branches: [main,` and `'release/**']` below it): the
		-- lines up to its closing bracket are one
		if startsFlow(stripped) then
			local depth = flowDepth(stripped)
			while depth > 0 and index < #raws do
				index += 1
				local more = stripComment(string.gsub(raws[index], "^%s+", ""))
				if more ~= "" then
					stripped = stripped .. " " .. more
					depth = flowDepth(stripped)
				end
			end
			if depth > 0 then
				fail("a flow collection is not closed", number)
			end
		end
		table.insert(lines, { indent = indent, text = stripped, raw = raw, line = number })
	end
	return parseLines(lines)
end

return yaml

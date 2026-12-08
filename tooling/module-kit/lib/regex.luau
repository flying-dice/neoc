--!nonstrict
-- A small backtracking regular-expression engine, for the kit: Luau's string patterns have no alternation, and the
-- kit's rules (doctor's DRY findings, the lock-file sources, the llvm-cov listing) are written as the regular
-- expressions they were in the Python kit, so they are kept as they were.
--
-- Supported (what the kit uses): literals, `.`, `[...]` and `[^...]` with ranges and the classes \d \s \w, the escapes
-- \d \D \s \S \w \W \b \n \t \r and an escaped punctuation mark, `^`, `$` (end, or before a final newline, as Python's),
-- groups `( )`, `(?: )`, lookahead `(?= )` and `(?! )`, alternation `|`, and the quantifiers `* + ? {n} {n,} {n,m}`,
-- greedy or lazy (`*?`). Bytes, not code points: every pattern here is ASCII. `compile(pattern, "s")` makes `.` take a
-- newline too (Python's re.S).

local regex = {}

local Regex = {}
Regex.__index = Regex

local function isWord(byte: number?): boolean
	return byte ~= nil and (byte == 95 or (byte >= 48 and byte <= 57) or (byte >= 65 and byte <= 90) or (byte >= 97 and byte <= 122))
end

local function inClass(class: string, byte: number): boolean
	if class == "d" then
		return byte >= 48 and byte <= 57
	elseif class == "s" then
		return byte == 32 or (byte >= 9 and byte <= 13)
	elseif class == "w" then
		return isWord(byte)
	end
	return false
end

local ESCAPES = { n = 10, t = 9, r = 13, f = 12, v = 11, a = 7, ["0"] = 0 }

local Parser = {}
Parser.__index = Parser

local function parseError(message: string)
	error({ kind = "ValueError", message = "bad regular expression: " .. message })
end

function Parser:peek(): string?
	return if self.i <= #self.p then string.sub(self.p, self.i, self.i) else nil
end

function Parser:parseAlt()
	local alts = { self:parseSeq() }
	while self:peek() == "|" do
		self.i += 1
		table.insert(alts, self:parseSeq())
	end
	if #alts == 1 then
		return alts[1]
	end
	return { t = "alt", alts = alts }
end

function Parser:parseSeq()
	local nodes = {}
	while true do
		local c = self:peek()
		if c == nil or c == "|" or c == ")" then
			break
		end
		table.insert(nodes, self:parseQuantified())
	end
	return { t = "seq", nodes = nodes }
end

function Parser:parseQuantified()
	local atom = self:parseAtom()
	while true do
		local c = self:peek()
		local min, max
		if c == "*" then
			min, max = 0, math.huge
			self.i += 1
		elseif c == "+" then
			min, max = 1, math.huge
			self.i += 1
		elseif c == "?" then
			min, max = 0, 1
			self.i += 1
		elseif c == "{" then
			local a, b, e = string.match(self.p, "^{(%d*),?(%d*)}()", self.i)
			local whole = string.match(self.p, "^{[%d,]*}", self.i)
			if not whole or (a == "" and b == "") then
				break
			end
			local hasComma = string.find(whole, ",", 1, true) ~= nil
			min = tonumber(a) or 0
			max = if hasComma then (tonumber(b) or math.huge) else min
			self.i = e
		else
			break
		end
		local lazy = false
		if self:peek() == "?" then
			lazy = true
			self.i += 1
		end
		atom = { t = "rep", node = atom, min = min, max = max, lazy = lazy }
	end
	return atom
end

function Parser:parseEscapeInSet(set)
	local c = string.sub(self.p, self.i, self.i)
	self.i += 1
	if c == "d" or c == "s" or c == "w" then
		table.insert(set.classes, { c, false })
		return nil
	elseif c == "D" or c == "S" or c == "W" then
		table.insert(set.classes, { string.lower(c), true })
		return nil
	end
	return ESCAPES[c] or string.byte(c)
end

function Parser:parseSet()
	-- self.i is just past "["
	local set = { t = "set", neg = false, ranges = {}, classes = {} }
	if self:peek() == "^" then
		set.neg = true
		self.i += 1
	end
	local first = true
	while true do
		local c = self:peek()
		if c == nil then
			parseError("unterminated character set")
		end
		if c == "]" and not first then
			self.i += 1
			break
		end
		first = false
		local lo
		if c == "\\" then
			self.i += 1
			lo = self:parseEscapeInSet(set)
		else
			lo = string.byte(c)
			self.i += 1
		end
		if lo ~= nil then
			local hi = lo
			if self:peek() == "-" and string.sub(self.p, self.i + 1, self.i + 1) ~= "]" and self.i + 1 <= #self.p then
				self.i += 1
				local h = self:peek()
				if h == "\\" then
					self.i += 1
					hi = ESCAPES[string.sub(self.p, self.i, self.i)] or string.byte(self.p, self.i)
					self.i += 1
				else
					hi = string.byte(h)
					self.i += 1
				end
			end
			table.insert(set.ranges, { lo, hi })
		end
	end
	return set
end

function Parser:parseAtom()
	local c = self:peek()
	self.i += 1
	if c == "(" then
		local kind = "capture"
		if string.sub(self.p, self.i, self.i + 1) == "?:" then
			kind = "plain"
			self.i += 2
		elseif string.sub(self.p, self.i, self.i + 1) == "?=" then
			kind = "ahead"
			self.i += 2
		elseif string.sub(self.p, self.i, self.i + 1) == "?!" then
			kind = "notahead"
			self.i += 2
		end
		local index
		if kind == "capture" then
			self.groups += 1
			index = self.groups
		end
		local inner = self:parseAlt()
		if self:peek() ~= ")" then
			parseError("missing )")
		end
		self.i += 1
		if kind == "capture" then
			return { t = "group", node = inner, index = index }
		elseif kind == "plain" then
			return inner
		end
		return { t = "look", node = inner, neg = kind == "notahead" }
	elseif c == "[" then
		return self:parseSet()
	elseif c == "." then
		return { t = "any" }
	elseif c == "^" then
		return { t = "bol" }
	elseif c == "$" then
		return { t = "eol" }
	elseif c == "\\" then
		local e = string.sub(self.p, self.i, self.i)
		self.i += 1
		if e == "d" or e == "s" or e == "w" then
			return { t = "set", neg = false, ranges = {}, classes = { { e, false } } }
		elseif e == "D" or e == "S" or e == "W" then
			return { t = "set", neg = false, ranges = {}, classes = { { string.lower(e), true } } }
		elseif e == "b" then
			return { t = "wordb" }
		elseif e == "" then
			parseError("bad escape at end of pattern")
		end
		return { t = "char", c = ESCAPES[e] or string.byte(e) }
	elseif c == "*" or c == "+" or c == "?" then
		parseError("nothing to repeat")
	end
	return { t = "char", c = string.byte(c) }
end

local function setMatches(node, byte: number): boolean
	local hit = false
	for _, r in node.ranges do
		if byte >= r[1] and byte <= r[2] then
			hit = true
			break
		end
	end
	if not hit then
		for _, cls in node.classes do
			if inClass(cls[1], byte) ~= cls[2] then
				hit = true
				break
			end
		end
	end
	return hit ~= node.neg
end

-- Matches `node` at byte index `i` of `s`, then calls `k(j)` with the index after it; returns k's result, or false.
local function run(node, st, i: number, k)
	local t = node.t
	local s = st.s
	if t == "char" then
		if string.byte(s, i) == node.c then
			return k(i + 1)
		end
		return false
	elseif t == "any" then
		local b = string.byte(s, i)
		if b ~= nil and (st.dotall or b ~= 10) then
			return k(i + 1)
		end
		return false
	elseif t == "set" then
		local b = string.byte(s, i)
		if b ~= nil and setMatches(node, b) then
			return k(i + 1)
		end
		return false
	elseif t == "seq" then
		local nodes = node.nodes
		local function step(index: number, at: number)
			if index > #nodes then
				return k(at)
			end
			return run(nodes[index], st, at, function(j)
				return step(index + 1, j)
			end)
		end
		return step(1, i)
	elseif t == "alt" then
		for _, alt in node.alts do
			local r = run(alt, st, i, k)
			if r then
				return r
			end
		end
		return false
	elseif t == "group" then
		local old = st.caps[node.index]
		local r = run(node.node, st, i, function(j)
			local previous = st.caps[node.index]
			st.caps[node.index] = { i, j }
			local result = k(j)
			if not result then
				st.caps[node.index] = previous
			end
			return result
		end)
		if not r then
			st.caps[node.index] = old
		end
		return r
	elseif t == "rep" then
		local inner, min, max, lazy = node.node, node.min, node.max, node.lazy
		local single = inner.t == "char" or inner.t == "any" or inner.t == "set"
		if single and not lazy then
			-- one byte per repetition: loop instead of recursing, so a long run of text cannot overflow the stack
			local n = 0
			local at = i
			while n < max do
				local b = string.byte(s, at)
				if b == nil then
					break
				end
				local ok
				if inner.t == "char" then
					ok = b == inner.c
				elseif inner.t == "any" then
					ok = st.dotall or b ~= 10
				else
					ok = setMatches(inner, b)
				end
				if not ok then
					break
				end
				n += 1
				at += 1
			end
			while n >= min do
				local r = k(i + n)
				if r then
					return r
				end
				n -= 1
			end
			return false
		end
		local function attempt(count: number, at: number)
			if lazy then
				if count >= min then
					local r = k(at)
					if r then
						return r
					end
				end
				if count < max then
					return run(inner, st, at, function(j)
						if j == at and count >= min then
							return false
						end
						return attempt(count + 1, j)
					end)
				end
				return false
			end
			if count < max then
				local r = run(inner, st, at, function(j)
					if j == at and count >= min then
						return false
					end
					return attempt(count + 1, j)
				end)
				if r then
					return r
				end
			end
			if count >= min then
				return k(at)
			end
			return false
		end
		return attempt(0, i)
	elseif t == "bol" then
		if i == 1 then
			return k(i)
		end
		return false
	elseif t == "eol" then
		if i == #s + 1 or (i == #s and string.byte(s, i) == 10) then
			return k(i)
		end
		return false
	elseif t == "wordb" then
		local before = i > 1 and isWord(string.byte(s, i - 1))
		local after = isWord(string.byte(s, i))
		if before ~= after then
			return k(i)
		end
		return false
	elseif t == "look" then
		local found = run(node.node, st, i, function()
			return true
		end)
		if (found and true or false) ~= node.neg then
			return k(i)
		end
		return false
	end
	error("regex: unknown node " .. tostring(t))
end

local function build(s: string, caps, start: number, stop: number, groups: number)
	local m = { start = start, stop = stop, groups = groups }
	m[0] = string.sub(s, start, stop - 1)
	for g = 1, groups do
		local c = caps[g]
		m[g] = c and string.sub(s, c[1], c[2] - 1) or nil
	end
	return m
end

-- The match at exactly `init` (1-based; default 1), or nil. `m[0]` is the text, `m[n]` group n (nil if unmatched),
-- `m.start` and `m.stop` its byte positions (stop is the index after the match).
function Regex:match(s: string, init: number?, anchoredEnd: boolean?)
	local st = { s = s, caps = {}, dotall = self.dotall }
	local at = init or 1
	local stop = run(self.ast, st, at, function(j)
		if anchoredEnd and j ~= #s + 1 then
			return false
		end
		return j
	end)
	if stop then
		return build(s, st.caps, at, stop, self.groups)
	end
	return nil
end

function Regex:fullmatch(s: string)
	return self:match(s, 1, true)
end

function Regex:search(s: string, init: number?)
	for at = init or 1, #s + 1 do
		local m = self:match(s, at)
		if m then
			return m
		end
	end
	return nil
end

--- Every non-overlapping match, as Python's finditer yields them.
function Regex:finditer(s: string)
	local out = {}
	local at = 1
	while at <= #s + 1 do
		local m = self:search(s, at)
		if not m then
			break
		end
		table.insert(out, m)
		at = if m.stop > m.start then m.stop else m.stop + 1
	end
	return out
end

--- Python's re.findall: the matches, or group 1 of each when the pattern has groups.
function Regex:findall(s: string)
	local out = {}
	for _, m in self:finditer(s) do
		table.insert(out, if self.groups >= 1 then (m[1] or "") else m[0])
	end
	return out
end

--- Python's re.sub with a function: `repl(match)` returns the replacement text.
function Regex:sub(s: string, repl)
	local out = {}
	local last = 1
	for _, m in self:finditer(s) do
		table.insert(out, string.sub(s, last, m.start - 1))
		table.insert(out, repl(m))
		last = m.stop
	end
	table.insert(out, string.sub(s, last))
	return table.concat(out)
end

--- Python's re.split for a pattern with no groups.
function Regex:split(s: string)
	local out = {}
	local last = 1
	for _, m in self:finditer(s) do
		if m.stop > m.start then
			table.insert(out, string.sub(s, last, m.start - 1))
			last = m.stop
		end
	end
	table.insert(out, string.sub(s, last))
	return out
end

function regex.compile(pattern: string, flags: string?)
	local parser = setmetatable({ p = pattern, i = 1, groups = 0 }, Parser)
	local ast = parser:parseAlt()
	if parser.i <= #pattern then
		parseError("unbalanced parenthesis")
	end
	return setmetatable({ ast = ast, groups = parser.groups, dotall = flags ~= nil and string.find(flags, "s", 1, true) ~= nil, pattern = pattern }, Regex)
end

--- Escapes `text` so it matches itself (Python's re.escape, for the characters this engine treats specially).
function regex.escape(text: string): string
	return (string.gsub(text, "[%^%$%.%*%+%?%(%)%[%]%{%}%|\\%-]", "\\%0"))
end

return regex

local function split(text, by)
	local out, from, n = {}, 1, 0
	while true do
		local at = string.find(text, by, from, true)
		n = n + 1
		if not at then out[n] = string.sub(text, from) return out end
		out[n] = string.sub(text, from, at - 1)
		from = at + 1
	end
end
-- The language itself, without a library: what a service's own code does. The same work is in bench.py, bench.mjs.

local function numbers()
	local inside = 0
	for py = 0, 159 do
		local ci = py / 80 - 1
		for px = 0, 239 do
			local cr, zr, zi, n = px / 80 - 2, 0, 0, 0
			while n < 60 do
				local r2, i2 = zr * zr, zi * zi
				if r2 + i2 > 4 then break end
				zi = 2 * zr * zi + ci
				zr = r2 - i2 + cr
				n = n + (1)
			end
			inside = inside + (n)
		end
	end
	local sieve = {} for i = 1, 300000 do sieve[i] = true end
	local count = 0
	for i = 2, 300000 do
		if sieve[i] then
			count = count + (1)
			for j = i * i, 300000, i do
				sieve[j] = false
			end
		end
	end
	local x = 1
	for _ = 1, 500000 do
		x = (x * 48271) % 2147483647
	end
	return inside + count + x
end

local function records()
	local rows = {}
	for i = 1, 60000 do
		table.insert(rows, {
			id = i,
			name = "user" .. i,
			score = (i * 7919) % 1000,
			active = i % 3 ~= 0,
			group = "g" .. (i % 50),
		})
	end
	local sums = {}
	local kept = {}
	for _, row in pairs(rows) do
		if row.active and row.score > 200 then
			sums[row.group] = (sums[row.group] or 0) + row.score
			table.insert(kept, { id = row.id, label = row.name, score = row.score * 2 })
		end
	end
	local total = 0
	for _, sum in pairs(sums) do
		total = total + (sum)
	end
	for _, row in pairs(kept) do
		total = total + (row.score)
	end
	return total
end

local function strings()
	local lines = {}
	for i = 1, 15000 do
		table.insert(lines, "id=" .. i .. ",name=item " .. i .. ",price=" .. (i % 97) .. ",tag=a;b;c")
	end
	local text = table.concat(lines, "\n")
	local total = 0
	for _, line in ipairs(split(text, "\n")) do
		for _, field in ipairs(split(line, ",")) do
			local at = string.find(field, "=", 1, true)
			if at then
				local key, value = string.sub(field, 1, at - 1), string.sub(field, at + 1)
				if key == "price" then
					total = total + (tonumber(value))
				elseif key == "tag" then
					total = total + (#split(value, ";"))
				elseif key == "name" then
					total = total + (#string.upper(value))
				end
			end
		end
	end
	return total
end

local function sorting()
	local rows = {}
	local x = 42
	for i = 1, 50000 do
		x = (x * 48271) % 2147483647
		rows[i] = { key = x % 100000, id = i }
	end
	table.sort(rows, function(a, b)
		if a.key ~= b.key then return a.key < b.key end
		return a.id < b.id
	end)
	local total = 0
	for i = 1, #rows, 1000 do
		total = total + (rows[i].key * i)
	end
	return total
end

local function coroutines()
	local function counter(start)
		local n = start
		return function(by)
			n = n + (by)
			return n
		end
	end
	local total = 0
	for i = 1, 100000 do
		local add = counter(i)
		add(1)
		total = total + (add(2))
	end
	for i = 1, 10000 do
		local thread = coroutine.create(function(first)
			local got = first
			for _ = 1, 10 do
				got = coroutine.yield(got + 1)
			end
			return got
		end)
		local value = i
		for _ = 1, 10 do
			local _, out = coroutine.resume(thread, value)
			value = out
		end
		total = total + (value)
	end
	return total
end

local escapes = { ['"'] = '\\"', ["\\"] = "\\\\", ["\n"] = "\\n", ["\t"] = "\\t" }
local function encode(value, out)
	local kind = type(value)
	if kind == "table" then
		if value[1] ~= nil or next(value) == nil then
			table.insert(out, "[")
			for i, item in ipairs(value) do
				if i > 1 then table.insert(out, ",") end
				encode(item, out)
			end
			table.insert(out, "]")
		else
			table.insert(out, "{")
			local first = true
			for key, item in pairs(value) do
				if not first then table.insert(out, ",") end
				first = false
				encode(key, out)
				table.insert(out, ":")
				encode(item, out)
			end
			table.insert(out, "}")
		end
	elseif kind == "string" then
		table.insert(out, '"')
		table.insert(out, (string.gsub(value, '["\\\n\t]', escapes)))
		table.insert(out, '"')
	else
		table.insert(out, tostring(value))
	end
end

local function decode(text)
	local at = 1
	local byte, sub, find = string.byte, string.sub, string.find
	local function space()
		while true do
			local b = byte(text, at)
			if b == 32 or b == 10 or b == 9 or b == 13 then at = at + (1) else return b end
		end
	end
	local value
	local function str()
		local from = at + 1
		at = from
		local escaped = false
		while true do
			local b = byte(text, at)
			if b == 34 then break end
			if b == 92 then
				escaped = true
				at = at + (1)
			end
			at = at + (1)
		end
		local raw = sub(text, from, at - 1)
		at = at + (1)
		if escaped then
			raw = string.gsub(raw, "\\(.)", { n = "\n", t = "\t", ['"'] = '"', ["\\"] = "\\" })
		end
		return raw
	end
	function value()
		local b = space()
		if b == 34 then
			return str()
		elseif b == 123 then
			local result = {}
			at = at + (1)
			if space() == 125 then at = at + (1) return result end
			while true do
				space()
				local key = str()
				space()
				at = at + (1)
				result[key] = value()
				local after = space()
				at = at + (1)
				if after == 125 then return result end
			end
		elseif b == 91 then
			local result = {}
			at = at + (1)
			if space() == 93 then at = at + (1) return result end
			while true do
				table.insert(result, value())
				local after = space()
				at = at + (1)
				if after == 93 then return result end
			end
		elseif b == 116 then
			at = at + (4)
			return true
		elseif b == 102 then
			at = at + (5)
			return false
		else
			local from, to = find(text, "^[%d%.eE+-]+", at)
			at = to + 1
			return tonumber(sub(text, from, to))
		end
	end
	return value()
end

local function json()
	local items = {}
	for i = 1, 3000 do
		items[i] = {
			id = i,
			title = 'Item "' .. i .. '"',
			price = i / 4,
			stock = i % 2 == 0,
			tags = { "red", "green", "blue" },
			size = { w = i, h = i * 2 },
		}
	end
	local out = {}
	encode({ items = items, total = 3000 }, out)
	local text = table.concat(out)
	local back = decode(text)
	local total = #text + back.total
	for _, item in pairs(back.items) do
		total = total + (item.price + #item.tags + item.size.h + #item.title)
	end
	return total
end

local function template()
	local page = "<li id={{id}} class=\"{{kind}}\"><b>{{name}}</b> costs {{price}} in {{place}}</li>\n"
	local safe = { ["&"] = "&amp;", ["<"] = "&lt;", [">"] = "&gt;" }
	local out = {}
	for i = 1, 20000 do
		local row = { id = i, kind = "row", name = "Thing <" .. i .. ">", price = i % 90, place = "A & B" }
		table.insert(out, (string.gsub(page, "{{(%w+)}}", function(name)
			return (string.gsub(tostring(row[name]), "[&<>]", safe))
		end)))
	end
	return #table.concat(out)
end

local ffi, bit = require("ffi"), require("bit")
local function buffers()
	local size = 40000
	local raw = ffi.new("uint8_t[?]", size * 16)
	local function at32(at) return ffi.cast("uint32_t*", raw + at) end
	for i = 0, size - 1 do
		local at = i * 16
		ffi.cast("uint32_t*", raw + at)[0] = i
		ffi.cast("double*", raw + at + 4)[0] = i * 0.5
		ffi.cast("uint16_t*", raw + at + 12)[0] = i % 65536
		raw[at + 14] = i % 256
	end
	local total = 0
	for i = 0, size - 1 do
		local at = i * 16
		total = total + ffi.cast("uint32_t*", raw + at)[0] + ffi.cast("double*", raw + at + 4)[0] + ffi.cast("uint16_t*", raw + at + 12)[0]
	end
	local a, b = 1, 0
	for i = 0, size * 16 - 1 do
		a = (a + raw[i]) % 65521
		b = (b + a) % 65521
	end
	return total + bit.bxor(a, b)
end

local function tree(depth)
	if depth == 0 then return { left = nil, right = nil } end
	return { left = tree(depth - 1), right = tree(depth - 1) }
end
local function walk(node)
	local left, right = node.left, node.right
	return 1 + (left and walk(left) or 0) + (right and walk(right) or 0)
end
local function churn()
	local long = tree(14)
	local total = 0
	for _ = 1, 100 do
		total = total + (walk(tree(10)))
	end
	return total + walk(long)
end

local Shape = {}
Shape.__index = Shape
function Shape.new(x, y)
	return setmetatable({ x = x, y = y }, Shape)
end
function Shape.move(self, dx, dy)
	self.x = self.x + (dx)
	self.y = self.y + (dy)
end
function Shape.area(self)
	return 0
end
function Shape.far(self)
	return self.x * self.x + self.y * self.y
end
local Rect = setmetatable({}, { __index = Shape })
Rect.__index = Rect
function Rect.new(x, y, w, h)
	return setmetatable({ x = x, y = y, w = w, h = h }, Rect)
end
function Rect.area(self)
	return self.w * self.h
end
local function methods()
	local shapes = {}
	for i = 1, 1000 do
		shapes[i] = i % 2 == 0 and Rect.new(i, i, 2, 3) or Shape.new(i, i)
	end
	local total = 0
	for _ = 1, 500 do
		for _, shape in pairs(shapes) do
			shape:move(1, -1)
			total = total + (shape:area() + shape:far() % 7)
		end
	end
	return total
end

local work = {
	{ "numbers", numbers }, { "records", records }, { "strings", strings }, { "sorting", sorting },
	{ "coroutines", coroutines }, { "json", json }, { "template", template }, { "buffers", buffers },
	{ "churn", churn }, { "methods", methods },
}
for _, entry in pairs(work) do
	local best, all, result = math.huge, {}, 0
	for _ = 1, 5 do
		local start = os.clock()
		result = entry[2]()
		table.insert(all, (os.clock() - start) * 1000)
	end
	table.sort(all)
	best = all[1]
	print(string.format("%s %.2f %.2f %.10g", entry[1], best, all[3], result))
end

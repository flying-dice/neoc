--!nocheck
-- zip and tar.gz archives made in Luau (Lute has no archive library): zip entries and gzip streams are DEFLATE-compressed (see `deflate`). Files are a table name -> bytes (sorted by name) or a list of
-- { name, bytes } to keep an order.

local M = {}

local crcTable = {}
for i = 0, 255 do
	local c = i
	for _ = 1, 8 do
		if bit32.band(c, 1) == 1 then
			c = bit32.bxor(0xEDB88320, bit32.rshift(c, 1))
		else
			c = bit32.rshift(c, 1)
		end
	end
	crcTable[i] = c
end

function M.crc32(data: string): number
	local c = 0xFFFFFFFF
	for i = 1, #data do
		c = bit32.bxor(crcTable[bit32.band(bit32.bxor(c, string.byte(data, i)), 0xFF)], bit32.rshift(c, 8))
	end
	return bit32.bxor(c, 0xFFFFFFFF)
end

local function le16(n: number): string
	return string.char(n % 256, math.floor(n / 256) % 256)
end

local function le32(n: number): string
	return string.char(n % 256, math.floor(n / 256) % 256, math.floor(n / 65536) % 256, math.floor(n / 16777216) % 256)
end

local function entries(files: any): { { string } }
	if #files > 0 then
		return files
	end
	local names = {}
	for name in files do
		table.insert(names, name)
	end
	table.sort(names)
	local out = {}
	for _, name in names do
		table.insert(out, { name, files[name] })
	end
	return out
end

-- DEFLATE (RFC 1951), one fixed-Huffman block: literals, and distance-1 matches for runs of one byte (found a chunk at a
-- time, so a few MiB of zeros compress to a few KiB without a byte loop). Enough for fixtures that must be a compressed
-- entry or expand past a size limit; not a general compressor.
local LEN_BASE = { 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258 }
local LEN_EXTRA = { 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0 }

local function reverse(v: number, n: number): number
	local r = 0
	for _ = 1, n do
		r = bit32.bor(bit32.lshift(r, 1), bit32.band(v, 1))
		v = bit32.rshift(v, 1)
	end
	return r
end

local fixedCode, fixedLen = {}, {}
for sym = 0, 287 do
	local code, len
	if sym <= 143 then
		code, len = 0x30 + sym, 8
	elseif sym <= 255 then
		code, len = 0x190 + (sym - 144), 9
	elseif sym <= 279 then
		code, len = sym - 256, 7
	else
		code, len = 0xC0 + (sym - 280), 8
	end
	fixedCode[sym], fixedLen[sym] = reverse(code, len), len
end

function M.deflate(data: string): string
	local out, nout = {}, 0
	local acc, nacc = 0, 0
	local function put(v: number, n: number)
		acc = bit32.bor(acc, bit32.lshift(v, nacc))
		nacc += n
		while nacc >= 8 do
			nout += 1
			out[nout] = string.char(bit32.band(acc, 0xFF))
			acc = bit32.rshift(acc, 8)
			nacc -= 8
		end
	end
	local function sym(s: number)
		put(fixedCode[s], fixedLen[s])
	end
	local function match(len: number)
		local idx = 1
		while idx < #LEN_BASE and LEN_BASE[idx + 1] <= len do
			idx += 1
		end
		sym(256 + idx)
		if LEN_EXTRA[idx] > 0 then
			put(len - LEN_BASE[idx], LEN_EXTRA[idx])
		end
		put(0, 5) -- distance 1
	end
	put(1, 1)
	put(1, 2)
	local n, i = #data, 1
	while i <= n do
		local b = string.byte(data, i)
		sym(b)
		i += 1
		if string.byte(data, i) == b then
			local rep = string.rep(string.char(b), 258)
			while n - i + 1 >= 3 do
				local len = math.min(258, n - i + 1)
				if string.sub(data, i, i + len - 1) == string.sub(rep, 1, len) then
					match(len)
					i += len
				else
					local k = 0
					while k < len and string.byte(data, i + k) == b do
						k += 1
					end
					if k >= 3 then
						match(k)
						i += k
					end
					break
				end
			end
		end
	end
	sym(256)
	if nacc > 0 then
		put(0, 8 - nacc)
	end
	return table.concat(out)
end

--- A zip archive (`stored`: no compression). Entry names ending in "/" are directories.
function M.zip(files: any, prefix: string?, stored: boolean?): string
	local body, central = {}, {}
	local offset, count = 0, 0
	for _, e in entries(files) do
		local name = (prefix or "") .. e[1]
		local data = e[2]
		local crc = M.crc32(data)
		local packed, method = data, 0
		if #data > 0 and not stored then
			packed, method = M.deflate(data), 8
		end
		local header = "PK\3\4" .. le16(20) .. le16(0) .. le16(method) .. le16(0) .. le16(0x21) .. le32(crc) .. le32(#packed) .. le32(#data) .. le16(#name) .. le16(0) .. name
		table.insert(body, header)
		table.insert(body, packed)
		local dir = string.sub(name, -1) == "/"
		table.insert(central, "PK\1\2" .. le16(20) .. le16(20) .. le16(0) .. le16(method) .. le16(0) .. le16(0x21) .. le32(crc) .. le32(#packed) .. le32(#data) .. le16(#name) .. le16(0) .. le16(0) .. le16(0) .. le16(0) .. le32(if dir then 0x10 else 0) .. le32(offset) .. name)
		offset += #header + #packed
		count += 1
	end
	local cd = table.concat(central)
	return table.concat(body) .. cd .. "PK\5\6" .. le16(0) .. le16(0) .. le16(count) .. le16(count) .. le32(#cd) .. le32(offset) .. le16(0)
end

local function octal(n: number, width: number): string
	return string.format("%0" .. (width - 1) .. "o", n) .. "\0"
end

--- A tar archive (ustar). `mtime` and `mode` default to 1700000000 and 0644.
function M.tar(files: any, prefix: string?, opts: { mtime: number?, mode: number? }?): string
	local o = opts or {}
	local out = {}
	for _, e in entries(files) do
		local name = (prefix or "") .. e[1]
		local data = e[2]
		assert(#name <= 100, "tar name too long: " .. name)
		local fields = name .. string.rep("\0", 100 - #name) .. octal(o.mode or 420, 8) .. octal(0, 8) .. octal(0, 8) .. octal(#data, 12) .. octal(o.mtime or 1700000000, 12)
		-- an entry { name, "", linkname } is a symbolic link to `linkname`
		local link = e[3]
		local kind = if link then "2" .. link .. string.rep("\0", 100 - #link) else "0" .. string.rep("\0", 100)
		local header = fields .. "        " .. kind .. "ustar\0" .. "00" .. string.rep("\0", 32) .. string.rep("\0", 32) .. octal(0, 8) .. octal(0, 8) .. string.rep("\0", 155)
		header = header .. string.rep("\0", 512 - #header)
		local sum = 0
		for i = 1, #header do
			sum += string.byte(header, i)
		end
		header = string.sub(header, 1, 148) .. string.format("%06o", sum) .. "\0 " .. string.sub(header, 157)
		table.insert(out, header)
		table.insert(out, data)
		local pad = (512 - #data % 512) % 512
		table.insert(out, string.rep("\0", pad))
	end
	table.insert(out, string.rep("\0", 1024))
	return table.concat(out)
end

--- gzip around a DEFLATE stream.
function M.gzip(data: string): string
	return "\31\139\8\0\0\0\0\0\0\255" .. M.deflate(data) .. le32(M.crc32(data)) .. le32(#data % 4294967296)
end

function M.targz(files: any, prefix: string?, opts: { mtime: number?, mode: number? }?): string
	return M.gzip(M.tar(files, prefix, opts))
end

return M

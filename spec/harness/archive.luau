--!nocheck
-- zip and tar.gz archives made in Luau (Lute has no archive library): entries are stored, not compressed (zip method 0,
-- gzip "stored" blocks), which every reader accepts. Files are a table name -> bytes (sorted by name) or a list of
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

--- A zip archive. Entry names ending in "/" are directories.
function M.zip(files: any, prefix: string?): string
	local body, central = {}, {}
	local offset, count = 0, 0
	for _, e in entries(files) do
		local name = (prefix or "") .. e[1]
		local data = e[2]
		local crc = M.crc32(data)
		local header = "PK\3\4" .. le16(20) .. le16(0) .. le16(0) .. le16(0) .. le16(0x21) .. le32(crc) .. le32(#data) .. le32(#data) .. le16(#name) .. le16(0) .. name
		table.insert(body, header)
		table.insert(body, data)
		local dir = string.sub(name, -1) == "/"
		table.insert(central, "PK\1\2" .. le16(20) .. le16(20) .. le16(0) .. le16(0) .. le16(0) .. le16(0x21) .. le32(crc) .. le32(#data) .. le32(#data) .. le16(#name) .. le16(0) .. le16(0) .. le16(0) .. le16(0) .. le32(if dir then 0x10 else 0) .. le32(offset) .. name)
		offset += #header + #data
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

--- gzip around stored blocks.
function M.gzip(data: string): string
	local out = { "\31\139\8\0\0\0\0\0\0\255" }
	local pos, n = 1, #data
	if n == 0 then
		table.insert(out, "\1\0\0\255\255")
	end
	while pos <= n do
		local len = math.min(65535, n - pos + 1)
		local final = if pos + len > n then 1 else 0
		table.insert(out, string.char(final) .. le16(len) .. le16(bit32.band(bit32.bnot(len), 0xFFFF)))
		table.insert(out, string.sub(data, pos, pos + len - 1))
		pos += len
	end
	table.insert(out, le32(M.crc32(data)) .. le32(n % 4294967296))
	return table.concat(out)
end

function M.targz(files: any, prefix: string?, opts: { mtime: number?, mode: number? }?): string
	return M.gzip(M.tar(files, prefix, opts))
end

return M

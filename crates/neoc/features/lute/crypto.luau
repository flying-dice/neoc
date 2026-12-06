local crypto = require("@lute/crypto")

local function hex(b: buffer): string
	local out = {}
	for i = 0, buffer.len(b) - 1 do
		table.insert(out, string.format("%02x", buffer.readu8(b, i)))
	end
	return table.concat(out)
end

print(hex(crypto.digest(crypto.hash.sha256, "abc")))
print(hex(crypto.digest(crypto.hash.sha1, "abc")))
print(hex(crypto.digest(crypto.hash.md5, "")))
print(hex(crypto.digest(crypto.hash.sha512, "abc")))
print(hex(crypto.digest(crypto.hash.blake2b256, "abc")))

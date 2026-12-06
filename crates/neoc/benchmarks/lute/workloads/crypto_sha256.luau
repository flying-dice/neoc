-- `@lute/crypto` sha256 of a 1 MiB message, once per operation.
local bench = require("./bench")
local crypto = require("@lute/crypto")

local options = bench.options()
local message = string.rep("0123456789abcdef", 65536)

bench.run(options, function()
	return crypto.digest(crypto.hash.sha256, message)
end, function(digest: buffer)
	local hex = {}
	for i = 0, buffer.len(digest) - 1 do
		hex[#hex + 1] = string.format("%02x", buffer.readu8(digest, i))
	end
	return table.concat(hex)
end)

local hash = require("@neoc/hash")

local sha256 = "\xBA\x78\x16\xBF\x8F\x01\xCF\xEA\x41\x41\x40\xDE\x5D\xAE\x22\x23"
    .. "\xB0\x03\x61\xA3\x96\x17\x7A\x9C\xB4\x10\xFF\x61\xF2\x00\x15\xAD"
local blake3 = "\x64\x37\xB3\xAC\x38\x46\x51\x33\xFF\xB6\x3B\x75\x27\x3A\x8D\xB5"
    .. "\x48\xC5\x58\x46\x5D\x79\xDB\x03\xFD\x35\x9C\x6C\xD5\xBD\x9D\x85"

local ok, err = pcall(hash.hash, "md4", "abc")
assert(not ok and tostring(err):find("argument #1 'algorithm'", 1, true))
assert(#hash.hash("sha256", "") == 32)

local function streaming()
    local hasher = hash.Hasher.new("blake3")
    return hasher:update("a"):update("bc"):digest()
end

return {
    { "sha256-short-one-shot", function() return hash.hash("sha256", "abc") end, sha256 },
    { "blake3-streaming", streaming, blake3 },
}

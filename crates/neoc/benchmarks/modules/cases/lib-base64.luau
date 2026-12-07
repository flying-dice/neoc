local base64 = require("@neoc/base64")

local encoded = string.rep("AAEC+//+", 4096) .. "YQ=="
local decoded = string.rep("\0\1\2\251\255\254", 4096) .. "a"
local token = string.rep("\251\255\254", 10) .. "\251\255"
local url_safe = string.rep("-__-", 10) .. "-_8"

assert(base64.decode("") == "")
assert(base64.decode_url_safe_no_pad(url_safe) == token)
local _, invalid_byte = base64.decode("ab*d")
assert(invalid_byte.kind == "invalid_byte" and invalid_byte.offset == 2 and invalid_byte.byte == 42)
local _, invalid_length = base64.decode("a")
assert(invalid_length.kind == "invalid_length" and invalid_length.length == 1)
local _, invalid_padding = base64.decode("YQ")
assert(invalid_padding.kind == "invalid_padding")
local _, invalid_last_symbol = base64.decode("YR==")
assert(invalid_last_symbol.kind == "invalid_last_symbol" and invalid_last_symbol.offset == 1 and invalid_last_symbol.byte == 82)

return {
    { "decode-standard-padded", function() return assert(base64.decode(encoded)) end, decoded },
    { "encode-url-safe-no-pad", function() return base64.encode_url_safe_no_pad(token) end, url_safe },
}

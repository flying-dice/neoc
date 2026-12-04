local base64 = require("ngx.base64")
local encoded = string.rep("AAEC+//+", 4096) .. "YQ=="
local decoded = string.rep("\0\1\2\251\255\254", 4096) .. "a"
local token = string.rep("\251\255\254", 10) .. "\251\255"
local url_safe = string.rep("-__-", 10) .. "-_8"
return {
    { "decode-standard-padded", function() return ngx.decode_base64(encoded) end, decoded },
    { "encode-url-safe-no-pad", function() return base64.encode_base64url(token) end, url_safe },
}

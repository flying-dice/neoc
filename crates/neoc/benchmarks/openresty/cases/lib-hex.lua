local hex = require("resty.string")
local payload = string.rep("\222\173\190\239", 2048)
local expected = string.rep("deadbeef", 2048)
return {
    { "encode-8-kib", function() return hex.to_hex(payload) end, expected },
}

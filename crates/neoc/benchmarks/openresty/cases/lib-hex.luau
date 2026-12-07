local hex = require("@neoc/hex")
local payload = string.rep("\222\173\190\239", 2048)
local expected = string.rep("deadbeef", 2048)
return {
    { "encode-8-kib", function() return hex.encode(payload) end, expected },
}

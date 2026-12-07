local u = require("@neoc/unicode")
local ascii = string.rep("Normalized identifier 0123 ", 512)
local mixed = string.rep("cafe\u{301} ", 2048)
return {
    { "ascii-nfc", function() return u.normalize(ascii, "nfc") end, ascii },
    { "compose", function() return u.normalize(mixed, "nfc") end, string.rep("café ", 2048) },
}

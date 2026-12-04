local utf8 = require("lua-utf8")
local ascii = string.rep("Normalized identifier 0123 ", 512)
local mixed = string.rep("cafe\204\129 ", 2048)
return {
    { "ascii-nfc", function() return utf8.normalize_nfc(ascii) end, ascii },
    { "compose", function() return utf8.normalize_nfc(mixed) end, string.rep("café ", 2048) },
}

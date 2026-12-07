local hex = require("@neoc/hex")
local raw = string.rep("\222\173\190\239", 2048)
local compact = string.rep("deadBEEF", 2048)
local spaced = string.rep("de ad\tBE ef\n", 2048)
local _, odd = hex.decode("z 12")
assert(odd.kind == "odd_length")
local _, invalid = hex.decode("de \tz0")
assert(invalid.kind == "invalid_character" and invalid.offset == 4)
return {
    { "compact", function() return assert(hex.decode(compact)) end, raw },
    { "spaced", function() return assert(hex.decode(spaced)) end, raw },
}

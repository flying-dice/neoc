local random = require("@neoc/random")

local count = 2048
local alphabet = "0123456789ABCDEF"
local sample = assert(random.random_string(count, alphabet))
assert(#sample == count and not sample:find("[^0-9A-F]"))
assert(assert(random.random_bytes(0)) == "")
local _, empty = random.random_string(count, "")
assert(empty.kind == "empty_alphabet")
local _, large = random.random_bytes(2 ^ 30 + 1)
assert(large.kind == "too_large" and large.max == 2 ^ 30)

return {
    { "random-string-ascii", function() return #assert(random.random_string(count, alphabet)) end, count },
    { "random-bytes", function() return #assert(random.random_bytes(count)) end, count },
}

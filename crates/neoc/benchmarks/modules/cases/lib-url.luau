local url = require("@neoc/url")

local plain = string.rep("alpha-01._~/", 4096)
local encoded = string.rep("caf%C3%A9+tea%20%26%20cake/", 2048)
local decoded = string.rep("café+tea & cake/", 2048)

assert(url.decode("%zz+") == "%zz+")
local _, utf8 = url.decode("%FF%FE")
assert(utf8.kind == "invalid_utf8")
local _, invalid = url.parse("not a url")
assert(invalid.kind == "invalid_url")

return {
    { "percent-decode-unescaped", function() return assert(url.decode(plain)) end, plain },
    { "percent-decode-escaped", function() return assert(url.decode(encoded)) end, decoded },
}

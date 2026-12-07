local url = require("@neoc/url")
local plain = string.rep("alpha-01._~/", 4096)
local encoded = string.rep("caf%C3%A9%2Btea%20%26%20cake/", 2048)
local decoded = string.rep("café+tea & cake/", 2048)
return {
    { "percent-decode-unescaped", function() return assert(url.decode(plain)) end, plain },
    { "percent-decode-escaped", function() return assert(url.decode(encoded)) end, decoded },
}

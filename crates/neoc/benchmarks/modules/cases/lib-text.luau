local text = require("@neoc/text")
local input = string.rep("a界e\u{301}", 2048)
local ending = { boundary = "char" }
return {
    { "short-prefix", function() return text.truncate(input, 7, ending) end, "a界e\u{301}..." },
    { "fits", function() return text.truncate(input, 9000, ending) end, input },
}

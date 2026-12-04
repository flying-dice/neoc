local random = require("resty.random")
local count = 2048
return {
    { "random-bytes", function() return #assert(random.bytes(count, true)) end, count },
}

local stringio = require("pl.stringio")
local payload = string.rep("neoc\0\255\n", 8192)
return {
    { "read-all-56-kib-string", function() return stringio.open(payload):read("*a") end, payload },
}

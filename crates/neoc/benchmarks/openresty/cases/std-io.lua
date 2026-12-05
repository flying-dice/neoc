local buffer = require("string.buffer")
local payload = string.rep("neoc\0\255\n", 8192)
return {
    { "read-all-56-kib-string", function() return buffer.new():set(payload):get() end, payload },
}

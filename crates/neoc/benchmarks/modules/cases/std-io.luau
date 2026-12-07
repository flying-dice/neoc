local io = require("@neoc/io")
local payload = string.rep("neoc\0\255\n", 8192)
local lines = "ab\r\n\255\0\nlast"
local empty = io.from_string("")
assert(empty:read(1) == nil)
assert(not pcall(empty.read, empty, -1))
local reader = io.from_string(lines)
assert(reader:read_line() == "ab" and reader:read_line() == "\255\0" and reader:read_line() == "last")
assert(reader:read_line() == nil)

return {
    { "read-all-56-kib-string", function()
        return assert(io.from_string(payload):read_all())
    end, payload },
    { "read-first-crlf-line", function()
        return assert(io.from_string(lines):read_line())
    end, "ab" },
}

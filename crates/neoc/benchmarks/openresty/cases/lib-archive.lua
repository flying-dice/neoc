local inflate = require("inflate")
local handle = assert(io.open("/opt/neoc-bench/archive.zip", "rb"))
local packed = assert(handle:read("*a"))
assert(handle:close())
local archive = inflate.new(packed)
local entry = "data/part-64.bin"
local expected = string.rep("\000\001\254\255", 256)
local count = 0
for _ in archive:files() do count = count + 1 end
assert(count == 64)
return {
    { "zip-read-entry", function() return assert(archive:unzip(entry, true)) end, expected },
}

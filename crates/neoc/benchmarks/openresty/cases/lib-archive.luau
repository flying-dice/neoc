local archive = require("@neoc/archive")
local fs = require("@neoc/fs")
local packed = assert(fs.read("/opt/neoc-bench/archive.zip"))
local zip = archive.Zip.from_bytes(packed)
local entry = "data/part-64.bin"
local expected = string.rep("\000\001\254\255", 256)
assert(#assert(zip:list()) == 64)
return {
    { "zip-read-entry", function() return assert(zip:read(entry)) end, expected },
}

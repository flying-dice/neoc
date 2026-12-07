local archive = require("@neoc/archive")

local files = {}
local data = string.rep("\0\1\xFE\xFF", 256)
for i = 1, 64 do files[string.format("data/part-%02d.bin", i)] = data end
local packed = assert(archive.Zip.create(files))
local zip = archive.Zip.from_bytes(packed)
local last = "data/part-64.bin"
local listed = assert(zip:list())
assert(#listed == 64 and listed[64].name == last and listed[64].size == #data)
local _, missing = zip:read("missing.bin")
assert(missing.kind == "not_found")
local _, limited = zip:read(last, { max_output_size = #data - 1 })
assert(limited.kind == "too_large")

return {
    { "zip-read-entry", function() return assert(zip:read(last)) end, data },
    { "zip-list-entries", function() return #assert(zip:list()) end, 64 },
}

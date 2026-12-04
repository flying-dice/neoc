-- Replay a keyed, on-disk cassette. The setup and recorded JSON match lib:vcr.
local json = require("cjson.safe")
local entries = {}
for i = 1, 64 do
    entries[i] = string.format('"job-%d":{"result":[{"id":%d,"tags":["build","release"]},null]}', i, i)
end
local path = os.tmpname()
local file = assert(io.open(path, "wb"))
assert(file:write("{" .. table.concat(entries, ",") .. "}"))
assert(file:close())
local function cassette()
    local recorded = assert(io.open(path, "rb"))
    local tape = assert(json.decode(recorded:read("*a")))
    assert(recorded:close())
    local used = {}
    return function(key)
        assert(not used[key], "duplicate cassette key")
        local result = assert(tape[key], "unrecorded key").result
        used[key] = true
        return result[1], result[2] ~= json.null and result[2] or nil
    end
end
local check = cassette()
assert(check("job-64").id == 64)
assert(not pcall(check, "job-64"))
return {
    { "open-and-replay-64-entries", function()
        local result, err = cassette()("job-64")
        return result.id == 64 and result.tags[2] == "release" and err == nil
    end, true },
}, function() assert(os.remove(path)) end

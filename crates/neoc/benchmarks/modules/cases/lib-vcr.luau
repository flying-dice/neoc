local vcr = require("@neoc/vcr")
local fs = require("@neoc/fs")
local tempfile = require("@neoc/tempfile")
local tape_file = assert(tempfile.tempfile { prefix = "neoc-bench-vcr-" })
local path = tape_file:path()
local entries = table.create(64)
for i = 1, 64 do
    entries[i] = string.format('"job-%d":{"result":[{"id":%d,"tags":["build","release"]},null]}', i, i)
end
assert(fs.write(path, "{" .. table.concat(entries, ",") .. "}"))
local config = { mode = "replay", path = path }
local function never() error("a replay must not run the call") end
local sample = assert(vcr.cassette(config))
local row, no_error = sample:play("job-64", never)
assert(row.id == 64 and no_error == nil)
local ok, err = pcall(function() sample:play("job-64", never) end)
assert(not ok and tostring(err):find("duplicate_key", 1, true))
local off = assert(vcr.cassette { mode = "off" })
local function live() return "live", nil end

return {
    { "open-and-replay-64-entries", function()
        local tape = assert(vcr.cassette(config))
        local result, replay_error = tape:play("job-64", never)
        return tape_file ~= nil and result.id == 64 and result.tags[2] == "release" and replay_error == nil
    end, true },
    { "off-calls-through", function() return off:play("job-64", live) end, "live" },
}

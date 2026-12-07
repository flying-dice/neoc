local test = require("@neoc/test")
local needle = "status=202"
local log = string.rep("job=queued status=102 elapsed_ms=45\n", 512) .. "job=accepted " .. needle
local text = test.expect(log)
local item = {}
local values = table.create(32, "other")
values[32] = item
local list = test.expect(values)
local ok, err = pcall(function()
    test.expect("small"):toContain("missing")
end)
assert(not ok and tostring(err):find("@neoc/test.Matcher:toContain: not_contained", 1, true))
test.expect("\0\255"):toContain("\255")

return {
    { "find-status-at-end-of-text", function()
        return select("#", text:toContain(needle))
    end, 0 },
    { "match-table-value-by-identity", function()
        return select("#", list:toContain(item))
    end, 0 },
}

local needle = "status=202"
local log = string.rep("job=queued status=102 elapsed_ms=45\n", 512) .. "job=accepted " .. needle
local item = {}
local values = {}
for i = 1, 31 do values[i] = "other" end
values[32] = item

local function assert_text()
    assert(log:find(needle, 1, true))
end

local function assert_member()
    for _, value in ipairs(values) do
        if value == item then return end
    end
    error("expected table value")
end

return {
    { "find-status-at-end-of-text", function() return select("#", assert_text()) end, 0 },
    { "match-table-value-by-identity", function() return select("#", assert_member()) end, 0 },
}

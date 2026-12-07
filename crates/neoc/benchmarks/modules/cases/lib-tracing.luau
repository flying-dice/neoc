local tracing = require("@neoc/tracing")
local fields = { route = "/jobs", attempts = 2, elapsed_ms = 45 }
local options = { level = "info" }
local result = { accepted = 42 }
local function complete()
    return result
end
local function fail()
    error("benchmark callback failed")
end
local ok, err = pcall(function()
    tracing.span("failed"):in_scope(fail)
end)
assert(not ok and tostring(err):find("benchmark callback failed", 1, true))
local ended = tracing.span("request", fields, options)
assert(ended:in_scope(complete) == result)
assert(ended:in_scope(complete) == result)

return {
    { "new-span-and-scope-callback", function()
        local span = tracing.span("request", fields, options)
        return span:in_scope(complete) == result
    end, true },
    { "record-on-ended-span", function()
        return select("#", ended:record("result", result))
    end, 0 },
}

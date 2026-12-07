local log = require("@neoc/log")
local logger = log.new({ level = "off", format = "json" })
local fields = { request = { id = "bench-42", route = "/jobs" } }
for i = 1, 24 do
    fields["tag-" .. i] = "value-" .. i
end
local child_fields = { method = "GET", status = 200 }
local ok, err = pcall(log.new, { level = "unknown" })
assert(not ok and tostring(err):find("@neoc/log.new: argument #1 'options'", 1, true))
assert(not pcall(logger.info, logger, "hidden", { true }))

return {
    { "filter-info-with-25-fields", function()
        return select("#", logger:info("hidden", fields))
    end, 0 },
    { "create-child-logger", function()
        local child = logger:with(child_fields)
        return type(child) == "userdata" and child ~= logger
    end, true },
}

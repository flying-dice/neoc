local logging = require("logging")
local logger = assert(logging.new(function() error("disabled level reached the sink") end, logging.OFF))
local fields = { request = { id = "bench-42", route = "/jobs" } }
for i = 1, 24 do fields["tag-" .. i] = "value-" .. i end
return {
    { "filter-info-with-25-fields", function() return select("#", logger:info("hidden", fields)) end, 0 },
}

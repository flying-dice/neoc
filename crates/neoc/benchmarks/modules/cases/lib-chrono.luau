local chrono = require("@neoc/chrono")

local input = "2026-01-20T16:30:00-05:00[America/New_York]"
local zoned = assert(chrono.ZonedDateTime.parse(input))
local pattern = "%Y-%m-%dT%H:%M:%S%:z"
local leap_day = "2024-02-29"

assert(zoned.timezone == "America/New_York" and zoned.offset_seconds == -18000)
local _, invalid = chrono.Date.new(2026, 2, 29)
assert(invalid.kind == "out_of_range")
local missing, format_error = zoned:format("%@@@invalid")
assert(missing == nil and format_error ~= nil)

return {
    { "zoned-date-time-format", function() return assert(zoned:format(pattern)) end, "2026-01-20T16:30:00-05:00" },
    { "leap-day-parse", function() return assert(chrono.Date.parse(leap_day)).ordinal end, 60 },
}

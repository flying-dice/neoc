local time = require("@neoc/time")
local duration = time.Duration
local input = "1h30m20s4ms5us6ns"
local a, b = duration.from_millis(101), duration.from_millis(202)
local value, err = duration.parse("20xs")
assert(value == nil and err.kind == "unknown_unit" and err.unit == "xs")
assert(duration.from_millis(1):minus(b):is_zero())

return {
    { "parse-six-duration-units", function()
        return assert(duration.parse(input)):as_nanos()
    end, 5420004005006 },
    { "add-millisecond-durations", function()
        return a:plus(b):as_millis()
    end, 303 },
}

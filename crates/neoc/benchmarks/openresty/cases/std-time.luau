local time = require("@neoc/time")
return {
    { "monotonic-clock-elapsed", function()
        return time.now():elapsed():as_nanos() >= 0
    end, true },
}

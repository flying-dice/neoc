local time = require("std:time")
return {
    { "monotonic-clock-elapsed", function()
        return time.now():elapsed():as_nanos() >= 0
    end, true },
}

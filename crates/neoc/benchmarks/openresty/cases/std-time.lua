local time = require("posix.time")
local clock_gettime = time.clock_gettime
local monotonic = assert(time.CLOCK_MONOTONIC)
return {
    { "monotonic-clock-elapsed", function()
        local first = assert(clock_gettime(monotonic))
        local second = assert(clock_gettime(monotonic))
        local elapsed_ns = (second.tv_sec - first.tv_sec) * 1e9 + second.tv_nsec - first.tv_nsec
        return elapsed_ns >= 0
    end, true },
}

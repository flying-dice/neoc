local ffi = require("ffi")
ffi.cdef[[struct fixture_timespec { long sec; long nsec; };
int clock_gettime(int, void *);]]
local first = ffi.new("struct fixture_timespec[1]")
local second = ffi.new("struct fixture_timespec[1]")
return {
    { "monotonic-clock-elapsed", function()
        assert(ffi.C.clock_gettime(1, first) == 0)
        assert(ffi.C.clock_gettime(1, second) == 0)
        return second[0].sec > first[0].sec
            or (second[0].sec == first[0].sec and second[0].nsec >= first[0].nsec)
    end, true },
}

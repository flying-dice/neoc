local ffi = require("ffi")
ffi.cdef[[
    struct fixture_tm {
        int sec, min, hour, mday, mon, year, wday, yday, isdst;
        long gmtoff;
        const char *zone;
    };
    char *strptime(const char *, const char *, struct fixture_tm *);
]]
local leap_day = "2024-02-29"
return {
    { "leap-day-parse", function()
        local value = ffi.new("struct fixture_tm[1]")
        local ending = ffi.C.strptime(leap_day, "%Y-%m-%d", value)
        assert(ending ~= nil and ending[0] == 0)
        return value[0].yday + 1
    end, 60 },
}

local date = require("pl.Date")
local parser = date.Format()
local leap_day = "2024-02-29"
return {
    { "leap-day-parse", function() return assert(parser:parse(leap_day)):yday() end, 60 },
}

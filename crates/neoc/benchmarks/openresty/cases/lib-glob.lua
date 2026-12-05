local fnmatch = require("posix.fnmatch").fnmatch
local pattern = "build-[0-9]*.json"
local path = "build-042.json"
return {
    { "match-filename-once", function() return fnmatch(pattern, path) == 0 end, true },
}

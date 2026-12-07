local glob = require("@neoc/glob")
local pattern = "build-[0-9]*.json"
local path = "build-042.json"
return {
    { "match-filename-once", function() return assert(glob.is_match(pattern, path)) end, true },
}

local path = require("pl.path")
local raw = string.rep("parent//./subdir/../", 64) .. "file.txt"
local expected = string.rep("parent/", 64) .. "file.txt"
return {
    { "normalize-64-relative-segments", function() return path.normpath(raw) end, expected },
    { "replace-file-extension", function() return path.splitext("report.txt") .. ".csv" end, "report.csv" },
}

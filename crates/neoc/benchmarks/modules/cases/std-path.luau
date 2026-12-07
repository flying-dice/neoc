local path = require("@neoc/path")
local raw = string.rep("parent//./subdir/../", 64) .. "file.txt"
local expected = string.rep("parent" .. path.separator, 64) .. "file.txt"
local _, err = path.with_extension("data.txt", "a/b")
assert(err.kind == "separator")
assert(path.normalize("") == ".")

return {
    { "normalize-64-relative-segments", function()
        return path.normalize(raw)
    end, expected },
    { "replace-file-extension", function()
        return assert(path.with_extension("report.txt", "csv"))
    end, "report.csv" },
}

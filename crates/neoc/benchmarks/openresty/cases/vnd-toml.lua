local toml = require("toml")
local entries = {}
for i = 1, 96 do
    entries[i] = string.format('[[jobs]]\nid = %d\nname = "job-%d"\nenabled = true\ntags = ["build", "release"]\n', i, i)
end
local text = table.concat(entries, "\n")
return {
    { "decode-array-of-tables", function()
        local rows = assert(toml.parse(text)).jobs
        return #rows == 96 and rows[1].id == 1 and rows[96].name == "job-96"
            and rows[48].enabled and rows[48].tags[2] == "release"
    end, true },
}

local toml = require("vnd:toml")
local entries = table.create(96)
for i = 1, 96 do
    entries[i] = `[[jobs]]\nid = {i}\nname = "job-{i}"\nenabled = true\ntags = ["build", "release"]\n`
end
local text = table.concat(entries, "\n")
local time_fields = '"キー" = "値"\nt = 07:32\nd = 1979-05-27\n'
local _, duplicate = toml.decode_string("a = 1\na = 2")
assert(duplicate.kind == "syntax" and duplicate.line == 2)
assert(next(assert(toml.decode_string("# empty document\n"))) == nil)

return {
    { "decode-array-of-tables", function()
        local rows = assert(toml.decode_string(text)).jobs
        return #rows == 96 and rows[1].id == 1 and rows[96].name == "job-96"
            and rows[48].enabled and rows[48].tags[2] == "release"
    end, true },
    { "decode-temporal-values", function()
        local doc = assert(toml.decode_string(time_fields))
        return doc.t == "07:32" and doc.d == "1979-05-27" and doc["キー"] == "値"
    end, true },
}

local csv = require("@neoc/csv")

local count = 512
local records = "name,age,admin\n" .. string.rep('"Doe, Ada",36,true\n', count)
local options = { types = { age = "number", admin = "boolean" } }
local quotes = '"a,b","say ""hi""","two\nlines"\n'

local _, mismatch = csv.parse("a,b\n1")
assert(mismatch.kind == "unequal_lengths" and mismatch.line == 2)
local _, coercion = csv.parse_records("name,age,admin\nAda,unknown,0", options)
assert(coercion.kind == "cannot_coerce" and coercion.column == "age")

local function parse_records()
    local rows = assert(csv.parse_records(records, options))
    local last = rows[#rows]
    return #rows == count and last.name == "Doe, Ada" and last.age == 36 and last.admin == true
end

return {
    { "typed-records", parse_records, true },
    { "quoted-fields", function() return table.concat(assert(csv.parse(quotes))[1], "|") end, 'a,b|say "hi"|two\nlines' },
}

local csv = require("ftcsv")
local count = 512
local records = "name,age,admin\n" .. string.rep('"Doe, Ada",36,true\n', count)
local quotes = '"a,b","say ""hi""","two\nlines"\n'
local record_options = { loadFromString = true }
local row_options = { loadFromString = true, headers = false }
return {
    { "typed-records", function()
        local rows = assert(csv.parse(records, ",", record_options))
        for _, row in ipairs(rows) do
            row.age = assert(tonumber(row.age))
            row.admin = row.admin == "true"
        end
        local last = rows[#rows]
        return #rows == count and last.name == "Doe, Ada" and last.age == 36 and last.admin == true
    end, true },
    { "quoted-fields", function() return table.concat(assert(csv.parse(quotes, ",", row_options))[1], "|") end,
        'a,b|say "hi"|two\nlines' },
}

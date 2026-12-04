local xml = require("vnd:quick_xml")
local items = table.create(128)
for i = 1, 128 do
    items[i] = `<item id="{i}"><name>Package {i}</name><state>active</state></item>`
end
local catalog = "<catalog>" .. table.concat(items) .. "</catalog>"
local plain = string.rep("Café & tea <dish> ", 127) .. "Café & tea <dish>"
local escaped = "<note>" .. string.rep("Café &amp; tea &lt;dish&gt; ", 127) .. "Café &amp; tea &lt;dish&gt;</note>"
local _, malformed = xml.decode_string("<unclosed")
assert(malformed.kind == "syntax")
local _, invalid_byte = xml.decode_string("<a>ok\255</a>")
assert(invalid_byte.kind == "invalid_utf8" and invalid_byte.offset == 5)

return {
    { "decode-repeated-elements", function()
        local rows = assert(xml.decode_string(catalog)).item
        return #rows == 128 and rows[1]["@id"] == "1" and rows[128].name == "Package 128"
            and rows[64].state == "active"
    end, true },
    { "decode-entities", function() return assert(xml.decode_string(escaped)) end, plain },
}

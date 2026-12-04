local xml = require("lxp.lom")
local items = {}
for i = 1, 128 do
    items[i] = string.format('<item id="%d"><name>Package %d</name><state>active</state></item>', i, i)
end
local catalog = "<catalog>" .. table.concat(items) .. "</catalog>"
local plain = string.rep("Café & tea <dish> ", 127) .. "Café & tea <dish>"
local escaped = "<note>" .. string.rep("Café &amp; tea &lt;dish&gt; ", 127) .. "Café &amp; tea &lt;dish&gt;</note>"
return {
    { "decode-repeated-elements", function()
        local rows = assert(xml.parse(catalog))
        return #rows == 128 and rows[1].attr.id == "1" and rows[128][1][1] == "Package 128"
            and rows[64][2][1] == "active"
    end, true },
    { "decode-entities", function() return assert(xml.parse(escaped))[1] end, plain },
}

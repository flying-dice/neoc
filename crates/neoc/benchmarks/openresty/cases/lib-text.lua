local utf8 = require("lua-utf8")
local input = string.rep("a界e\204\129", 2048)
local function truncate(text, width)
    if utf8.width(text) <= width then return text end
    local remaining = width - 3
    local finish = 0
    for start, codepoint in utf8.codes(text) do
        local cell_width = utf8.width(codepoint)
        if cell_width > remaining then
            finish = start - 1
            break
        end
        remaining = remaining - cell_width
    end
    return text:sub(1, finish) .. "..."
end
return {
    { "short-prefix", function() return truncate(input, 7) end, "a界e\204\129..." },
    { "fits", function() return truncate(input, 9000) end, input },
}

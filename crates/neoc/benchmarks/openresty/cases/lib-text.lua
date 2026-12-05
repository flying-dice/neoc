local text = require("terminal.text.width")
local input = string.rep("a界e\204\129", 2048)
return {
    { "fits", function() return text.truncate_ellipsis(9000, input, "right", "...") end, input },
}

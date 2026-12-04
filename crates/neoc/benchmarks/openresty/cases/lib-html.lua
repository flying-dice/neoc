local template = require("resty.template")
local plain = string.rep("A café with milk. ", 512)
local sparse = plain .. "<a>"
local dense = string.rep("<&\">", 1024)
return {
    { "sparse", function() return template.escape(sparse) end, plain .. "&lt;a&gt;" },
    { "dense", function() return template.escape(dense) end, string.rep("&lt;&amp;&quot;&gt;", 1024) },
}

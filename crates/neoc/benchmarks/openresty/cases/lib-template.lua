local template = require("resty.template")
local source = "{% for _, row in ipairs(rows) do %}{{ row.name:upper() }}={{ row.count }}\n{% end %}"
local row = { name = "metric", count = 42 }
local context = { rows = {} }
for i = 1, 32 do context.rows[i] = row end
local expected = string.rep("METRIC=42\n", #context.rows)
local compiled = assert(template.compile(source))
return {
    { "one-shot-loop-render", function() return template.compile(source, "no-cache", true)(context) end, expected },
    { "compiled-loop-render", function() return compiled(context) end, expected },
}

local template = require("@neoc/template")

local source = "{% for row in rows %}{{ row.name | upper }}={{ row.count }}\n{% endfor %}"
local row = { name = "metric", count = 42 }
local context = { rows = table.create(32, row) }
local expected = string.rep("METRIC=42\n", #context.rows)
local compiled = assert(template.compile(source))

local _, syntax = template.compile("{% if %}")
assert(syntax.kind == "syntax")
local _, missing = compiled:render({})
assert(missing.kind == "failed")
assert(template.render("{{ tag }}", { tag = "<b>" }, { autoescape = true }) == "&lt;b&gt;")

return {
    { "one-shot-loop-render", function() return assert(template.render(source, context)) end, expected },
    { "compiled-loop-render", function() return assert(compiled:render(context)) end, expected },
}

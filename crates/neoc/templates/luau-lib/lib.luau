--!strict
-- `require("{{module}}")`. A library of several files is a folder instead: `{{module}}/init.luau` is the module and
-- `require("{{module}}.helpers")` is `{{module}}/helpers.luau`.
local M = {}

function M.greet(name: string): string
    return `hello, {name}`
end

return M

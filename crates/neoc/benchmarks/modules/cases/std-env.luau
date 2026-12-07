local env = require("@neoc/env")
local key = if env.family == "windows" then "Path" else "PATH"
local expected = assert(env.var(key))
local missing = "_NEOC_BENCHMARK_7CF0E33D_NOT_SET"
local value, err = env.var(missing)
assert(value == nil and err.kind == "not_present" and err.name == missing)
assert(not pcall(env.var, 1))

return {
    { "list-process-environment", function()
        local vars = env.vars()
        if env.family == "windows" then
            for name, value in vars do
                if name:lower() == "path" then
                    return value
                end
            end
        end
        return vars[key]
    end, expected },
    { "lookup-path-variable", function() return env.var(key) end, expected },
}

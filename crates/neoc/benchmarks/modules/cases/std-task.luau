local task = require("@neoc/task")
local function add(a, b)
    return a + b
end
local function unexpected()
    error("cancelled body ran")
end
local pending = task.delay(60, unexpected)
assert(pending:cancel() and not pending:cancel())
local value, err = pending:await()
assert(value == nil and err.kind == "cancelled")

return {
    { "spawn-await-return-value", function()
        return assert(task.spawn(add, 11, 31):await())
    end, 42 },
    { "defer-await-return-value", function()
        return assert(task.defer(add, 21, 21):await())
    end, 42 },
}

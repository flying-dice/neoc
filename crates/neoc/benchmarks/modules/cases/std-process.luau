local process = require("@neoc/process")
local env = require("@neoc/env")
local windows = env.family == "windows"
local command = {
    program = if windows then "cmd.exe" else "/bin/sh",
    args = if windows then { "/D", "/C", "echo benchmark" } else { "-c", "printf benchmark" },
}
local bad = { program = "", stdin = "null", stdout = "null", stderr = "null" }
local absent, err = process.spawn(bad)
assert(absent == nil and err.kind == "invalid_input")

return {
    { "spawn-read-pipe-and-wait", function()
        local child = assert(process.spawn(command))
        local output = ""
        while true do
            local chunk, reason = child:read()
            assert(reason == nil)
            if chunk == nil then
                break
            end
            output ..= chunk
        end
        local status = assert(child:wait())
        child:close()
        return status.success and status.code == 0 and output:match("^benchmark[\r\n]*$") ~= nil
    end, true },
    { "reject-empty-program", function()
        local child, reason = process.spawn(bad)
        return child == nil and reason.kind == "invalid_input"
    end, true },
}

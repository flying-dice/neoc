local portable_pty = require("vnd:portable_pty")
local body = string.rep("0123456789abcdef", 64)
local print_and_exit = {
    program = "/bin/sh",
    args = { "-c", [[printf '%s\n' "$1"]], "bench", body },
    rows = 24,
    cols = 80,
}
local fail_and_exit = { program = "/bin/sh", args = { "-c", "exit 7" } }
local _, refused = portable_pty.spawn_command { program = "/bin/sh", rows = 0 }
assert(refused.kind == "invalid_input")

return {
    { "spawn-read-1-kib-and-wait", function()
        local pty = assert(portable_pty.spawn_command(print_and_exit))
        local chunks, ended = {}, false
        while not ended do
            local chunk = assert(pty:read(512), "terminal closed before the output line")
            chunks[#chunks + 1] = chunk
            ended = chunk:find("\n", 1, true) ~= nil
        end
        local status = assert(pty:wait())
        pty:close()
        return status.success and table.concat(chunks):match("^([^\r\n]+)\r?\n$") == body
    end, true },
    { "spawn-and-get-exit-code", function()
        local pty = assert(portable_pty.spawn_command(fail_and_exit))
        local status = assert(pty:wait())
        pty:close()
        return status.exit_code
    end, 7 },
}

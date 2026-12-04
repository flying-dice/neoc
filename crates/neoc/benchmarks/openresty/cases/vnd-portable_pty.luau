local pty = require("vnd:portable_pty")
local command = { program = "/bin/sh", args = { "-c", "test -t 1 && exit 7" } }
return {
    { "spawn-tty-verify-exit-code", function()
        local child = assert(pty.spawn_command(command))
        local status = assert(child:wait())
        child:close()
        return status.exit_code
    end, 7 },
}

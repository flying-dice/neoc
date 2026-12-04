local pipe = require("ngx.pipe")
local command = { "/usr/bin/script", "-qec", "test -t 1 && exit 7", "/dev/null" }
return {
    { "spawn-tty-verify-exit-code", function()
        local child = assert(pipe.spawn(command))
        assert(child:stdout_read_all() == "")
        local success, reason, code = child:wait()
        assert(not success and reason == "exit")
        return code
    end, 7 },
}

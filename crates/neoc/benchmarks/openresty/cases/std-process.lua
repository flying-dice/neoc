local pipe = require("ngx.pipe")
local command = { "/bin/sh", "-c", "printf benchmark" }
return {
    { "spawn-read-pipe-and-wait", function()
        local child = assert(pipe.spawn(command))
        local output = assert(child:stdout_read_all())
        local success, reason, code = child:wait()
        return success and reason == "exit" and code == 0 and output == "benchmark"
    end, true },
}

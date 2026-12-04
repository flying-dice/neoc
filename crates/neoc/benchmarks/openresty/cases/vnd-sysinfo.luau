local sysinfo = require("vnd:sysinfo")
local system = assert(sysinfo.system())
local total = system:memory().total
assert(total > 0)
return {
    { "read-cached-memory-snapshot", function()
        local snapshot = system:memory()
        return snapshot.total == total and snapshot.used > 0 and snapshot.available > 0 and snapshot.free > 0
    end, true },
}

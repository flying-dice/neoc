local sysinfo = require("vnd:sysinfo")
local system = assert(sysinfo.system())
local first_snapshot = system:processes()
local count = #first_snapshot
assert(count > 0 and system:process(4294967295) == nil)
local first_pid = first_snapshot[1].pid
local last_pid = first_snapshot[count].pid

return {
    { "read-process-snapshot", function()
        local processes = system:processes()
        return #processes == count and processes[1].pid == first_pid and processes[count].pid == last_pid
    end, true },
    { "read-one-process", function() return assert(system:process(first_pid)).pid == first_pid end, true },
}

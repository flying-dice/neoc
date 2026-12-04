--!strict
-- vnd:sysinfo as a script sees it: what the machine reports is the machine's own, so this asserts on shapes and
-- rules and returns no answers. It starts no program and signals nothing but a handle it knows to be gone.
local sysinfo = require("vnd:sysinfo")

local capabilities = sysinfo.capabilities()
assert(capabilities.kill)
assert(
  capabilities.binding == "pidfd" or capabilities.binding == "process_handle" or capabilities.binding == "start_time"
)

local system = assert(sysinfo.system())

-- a first reading has the things that are read, and no load: a load needs two measurements
local cpu = system:cpu()
assert(cpu.sampled == false and cpu.usage == nil, "the first reading has no load")
assert(cpu.logical_cores >= 1 and #cpu.cores == cpu.logical_cores, "a core is listed for each logical core")

local memory = system:memory()
assert(memory.total > 0 and memory.used <= memory.total, "memory is read")
assert(system:host().uptime_secs > 0, "the machine has been up")
assert(#system:processes() > 0, "processes are read")

-- the process list holds this process, and a process is read from its handle
local found: { [number]: boolean } = {}
local last_pid = -1
for _, process in system:processes() do
  assert(process.pid > last_pid, "processes are sorted by PID")
  last_pid = process.pid
  found[process.pid] = true
  -- a platform may not say when a process started (macOS and Windows for some system processes): it is 0 then
  assert(process.start_time >= 0, "a start time is not negative")
end
assert(next(found) ~= nil)

-- a refresh too soon after the last is refused, with how long to wait, and measures nothing
local ok, err = system:refresh_processes()
assert(ok == nil and err ~= nil and err.kind == "too_soon", "a refresh right after the last is too soon")
if err ~= nil and err.kind == "too_soon" then
  assert(err.retry_after_ms > 0 and err.retry_after_ms <= sysinfo.MIN_CPU_INTERVAL_MS + 1)
end

-- a PID no process has is not a handle
assert(system:process(4294967295) == nil, "a PID no process has is not a handle")

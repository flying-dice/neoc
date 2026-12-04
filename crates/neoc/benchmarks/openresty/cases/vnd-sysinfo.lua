local file = assert(io.open("/proc/meminfo", "r"))
local bytes = assert(file:read("*a"))
assert(file:close())
local function kib(field)
    return assert(tonumber(bytes:match(field .. ":%s*(%d+) kB"))) * 1024
end
local total, available, free = kib("MemTotal"), kib("MemAvailable"), kib("MemFree")
local used = total - available
assert(total > 0)
return {
    { "read-cached-memory-snapshot", function()
        local snapshot = { total = total, available = available, free = free, used = used }
        return snapshot.total == total and snapshot.used > 0 and snapshot.available > 0 and snapshot.free > 0
    end, true },
}

-- Snapshot the same 128 in-memory services. Neither runtime calls systemd.
local services = {}
for i = 1, 128 do
    local label = string.format("app-%03d", i)
    services[label] = { label = label, description = "Worker service " .. i, state = "running",
        autostart = true, program = "/bin/sh", args = {"-c", "echo worker"} }
end
local function copy(row)
    return {label=row.label, description=row.description, state=row.state, autostart=row.autostart,
        program=row.program, args={unpack(row.args)}}
end
return {
    { "mock-list-128-services", function()
        local rows = {}
        for _, row in pairs(services) do rows[#rows + 1] = copy(row) end
        table.sort(rows, function(a, b) return a.label < b.label end)
        return #rows == 128 and rows[1].label == "app-001" and rows[128].label == "app-128"
            and rows[64].state == "running"
    end, true },
    { "mock-get-one-service", function() return copy(services["app-064"]).description end, "Worker service 64" },
}

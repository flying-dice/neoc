local service_manager = require("vnd:service_manager")
local seeds = table.create(128)
for i = 1, 128 do
    seeds[i] = {
        label = string.format("app-%03d", i),
        description = `Worker service {i}`,
        state = "running",
        autostart = true,
        program = "/bin/sh",
        args = { "-c", "echo worker" },
    }
end
local manager = service_manager.mock(seeds)
local missing, no_error = manager:get("missing")
assert(missing == nil and no_error == nil)
local _, invalid = manager:install { label = "app 001", program = "/bin/sh" }
assert(invalid.kind == "invalid_input")

return {
    { "mock-list-128-services", function()
        local services = assert(manager:list())
        return #services == 128 and services[1].label == "app-001" and services[128].label == "app-128"
            and services[64].state == "running"
    end, true },
    { "mock-get-one-service", function() return assert(manager:get("app-064")).description end, "Worker service 64" },
}

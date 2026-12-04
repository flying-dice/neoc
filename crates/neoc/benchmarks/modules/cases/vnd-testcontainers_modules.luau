local containers = require("vnd:testcontainers_modules")
local no_image, refused = pcall(containers.generic, {})
assert(not no_image and tostring(refused):find("argument #1 'image'", 1, true))

local ready = {
    image = "alpine",
    tag = "3.20",
    cmd = { "sh", "-c", "trap 'exit 0' TERM; echo neoc-ready; while :; do sleep 1 & wait $!; done" },
    wait = { type = "stdout", message = "neoc-ready" },
}
local port = {
    image = "alpine",
    tag = "3.20",
    cmd = { "sh", "-c", "trap 'exit 0' TERM; echo neoc-ready; while :; do sleep 1 & wait $!; done" },
    ports = { 8080 },
    wait = { type = "stdout", message = "neoc-ready" },
}

return {
    { "start-ready-stop-alpine", function()
        local running = assert(containers.generic(ready))
        local host = running:host()
        assert(running:stop())
        return host
    end, "127.0.0.1" },
    { "start-ready-stop-with-port", function()
        local running = assert(containers.generic(port))
        local snapshot = running:port(8080)
        assert(running:stop())
        return snapshot > 0 and snapshot <= 65535
    end, true },
}

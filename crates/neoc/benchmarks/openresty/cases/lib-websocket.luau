local websocket = require("@neoc/websocket")
local env = require("@neoc/env")
local base = assert(env.var("NEOC_BENCH_UPSTREAM"))
local peer = assert(websocket.connect("ws://" .. base .. "/echo", { connect_timeout = 5 }))
local binary = string.rep("\000\255abcdef", 1024)
local text = "Café is ready."
return {
    { "persistent-binary-echo-8-kib", function()
        assert(peer:send_binary(binary))
        local message = assert(peer:receive())
        return message.kind == "binary" and message.data == binary
    end, true },
    { "persistent-unicode-text-echo", function()
        assert(peer:send(text))
        local message = assert(peer:receive())
        return message.kind == "text" and message.data == text
    end, true },
}

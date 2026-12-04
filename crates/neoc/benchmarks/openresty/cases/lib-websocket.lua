local client = require("resty.websocket.client")
local peer = assert(client:new({ timeout = 5000, max_payload_len = 8192 }))
assert(peer:connect("ws://" .. assert(os.getenv("NEOC_BENCH_UPSTREAM")) .. "/echo"))
local binary = string.rep("\000\255abcdef", 1024)
local text = "Café is ready."
return {
    { "persistent-binary-echo-8-kib", function()
        assert(peer:send_binary(binary))
        local data, kind = peer:recv_frame()
        return kind == "binary" and data == binary
    end, true },
    { "persistent-unicode-text-echo", function()
        assert(peer:send_text(text))
        local data, kind = peer:recv_frame()
        return kind == "text" and data == text
    end, true },
}

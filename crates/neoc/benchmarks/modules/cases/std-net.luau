local net = require("@neoc/net")
local listener = assert(net.TcpListener.bind("127.0.0.1:0"))
local address = assert(listener:addr())
local port = tonumber(address:match("^127%.0%.0%.1:(%d+)$"))
assert(port and port > 0 and port < 65536)
local invalid, err = net.TcpListener.bind("127.0.0.1:99999")
assert(invalid == nil and err.kind == "invalid_input")

return {
    { "listener-address", function()
        return assert(listener:addr())
    end, address },
    { "bind-occupied-loopback-port", function()
        assert(listener)
        local duplicate, reason = net.TcpListener.bind(address)
        return duplicate == nil and reason.kind == "addr_in_use"
    end, true },
}

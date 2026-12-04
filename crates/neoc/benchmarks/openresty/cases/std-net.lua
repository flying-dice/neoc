local socket = require("socket")
local listener = assert(socket.bind("127.0.0.1", 0))
local ip, port = listener:getsockname()
local address = ip .. ":" .. port
return {
    { "listener-address", function()
        local host, number = listener:getsockname()
        return host .. ":" .. number
    end, address },
    { "bind-occupied-loopback-port", function()
        local duplicate, reason = socket.bind(ip, port)
        return duplicate == nil and reason == "address already in use"
    end, true },
}, function() assert(listener:close()) end

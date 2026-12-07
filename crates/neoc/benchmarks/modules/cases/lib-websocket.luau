local websocket = require("@neoc/websocket")
local process = require("@neoc/process")
local peer = assert(process.spawn { program = "python3", args = { "-u", "-c", [[
import base64
import hashlib
import socket
import struct

with socket.socket() as listener:
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    listener.settimeout(15)
    print(listener.getsockname()[1], flush=True)
    conn, _ = listener.accept()
    with conn, conn.makefile("rb") as stream:
        conn.settimeout(15)
        conn.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        assert stream.readline() == b"GET /echo HTTP/1.1\r\n"
        headers = {}
        for line in iter(stream.readline, b"\r\n"):
            name, value = line.split(b":", 1)
            headers[name.lower()] = value.strip()
        key = headers[b"sec-websocket-key"] + b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        encoded = base64.b64encode(hashlib.sha1(key).digest())
        conn.sendall(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                     b"Sec-WebSocket-Accept: " + encoded + b"\r\n\r\n")
        while head := stream.read(2):
            flags, size = head
            assert flags in (0x81, 0x82, 0x88) and size & 0x80
            size &= 0x7f
            if size == 126:
                size = struct.unpack("!H", stream.read(2))[0]
            assert size <= 8192
            mask = (stream.read(4) * ((size + 3) // 4))[:size]
            masked = stream.read(size)
            data = (int.from_bytes(masked, "big") ^ int.from_bytes(mask, "big")).to_bytes(size, "big")
            length = bytes([size]) if size < 126 else b"\x7e" + struct.pack("!H", size)
            conn.sendall(bytes([flags]) + length + data)
            if flags == 0x88:
                break
]] } })
local port = assert(tonumber(assert(peer:read())))
local socket = assert(websocket.connect(`ws://127.0.0.1:{port}/echo`, { connect_timeout = 5 }))
local binary = string.rep("\000\255abcdef", 1024)
local text = "Café is ready."
local _, invalid = websocket.connect("not a URL")
assert(invalid.kind == "invalid_url")

return {
    { "persistent-binary-echo-8-kib", function()
        assert(socket:send_binary(binary))
        local message = assert(socket:receive())
        return peer ~= nil and message.kind == "binary" and message.data == binary
    end, true },
    { "persistent-unicode-text-echo", function()
        assert(socket:send(text))
        local message = assert(socket:receive())
        return peer ~= nil and message.kind == "text" and message.data == text
    end, true },
}

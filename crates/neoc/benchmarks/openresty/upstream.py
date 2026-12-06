"""Disposable HTTP and WebSocket peer."""
from base64 import b64encode
from hashlib import sha1
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import socket
import struct

RECORDS = {
    "status": 202,
    "result": "accepted",
    "records": [{"id": i, "name": f"build-{i}", "complete": True} for i in range(512)],
}


class Fixture(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    disable_nagle_algorithm = True

    def log_message(self, *_):
        pass

    def reply(self, status, value, headers_only=False):
        raw = json.dumps(value, separators=(",", ":")).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        if not headers_only:
            self.wfile.write(raw)

    def do_HEAD(self):
        if self.path == "/result":
            self.reply(200, RECORDS, headers_only=True)
        else:
            self.reply(404, {"message": "unknown fixture"}, headers_only=True)

    def do_GET(self):
        path = self.path
        if path == "/health":
            self.reply(200, {"ready": True})
        elif path == "/result":
            self.reply(200, RECORDS)
        elif path == "/echo" and self.headers.get("Upgrade", "").lower() == "websocket":
            self.websocket()
        else:
            self.reply(404, {"message": "unknown fixture"})

    def websocket(self):
        key = self.headers["Sec-WebSocket-Key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        accept = b64encode(sha1(key.encode()).digest()).decode()
        self.send_response(101)
        self.send_header("Upgrade", "websocket")
        self.send_header("Connection", "Upgrade")
        self.send_header("Sec-WebSocket-Accept", accept)
        self.end_headers()
        self.close_connection = True
        self.connection.settimeout(30)
        self.connection.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        try:
            self.echo_frames()
        except (BrokenPipeError, ConnectionResetError, TimeoutError):
            pass

    def echo_frames(self):
        while head := self.rfile.read(2):
            flags, size = head
            if flags not in (0x81, 0x82, 0x88) or not size & 0x80:
                raise ValueError("unexpected echo frame flags")
            size &= 0x7f
            if size == 126:
                size = struct.unpack("!H", self.rfile.read(2))[0]
            if size > 8192:
                raise ValueError("echo frame exceeds the fixture limit")
            mask = (self.rfile.read(4) * ((size + 3) // 4))[:size]
            masked = self.rfile.read(size)
            raw = (int.from_bytes(masked, "big") ^ int.from_bytes(mask, "big")).to_bytes(size, "big")
            length = bytes([size]) if size < 126 else b"\x7e" + struct.pack("!H", size)
            self.wfile.write(bytes([flags]) + length + raw)
            if flags == 0x88:
                break


if __name__ == "__main__":
    with ThreadingHTTPServer(("0.0.0.0", 8080), Fixture) as server:
        server.serve_forever()

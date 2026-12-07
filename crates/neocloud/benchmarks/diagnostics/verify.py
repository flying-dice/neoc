"""Exercise the collector, allowlist and a controlled timeout on a disposable local node."""
import argparse
from datetime import datetime, timezone
import gzip
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
from threading import Thread
import time
import uuid

from neocloud.helpers import Node
from report import export, summarize, write_timeline


class SlowUpstream(BaseHTTPRequestHandler):
    def do_GET(self):
        time.sleep(1.5)
        self.send_response(200)
        self.end_headers()

    def log_message(self, *_):
        pass


def verify(binary, folder, bridge, port):
    folder.mkdir()
    marker = "private-" + uuid.uuid4().hex
    service = "neoc-verify-" + uuid.uuid4().hex
    start = datetime.now(timezone.utc).isoformat()
    source = f'''
local http = require("neocloud:http")
local client = require("@neoc/http")
local trace = require("@neoc/tracing")
http.on_request(function()
    trace.span("{marker}", {{test="{marker}"}}):in_scope(function() return 1 end)
    local reply, err = client.fetch("http://127.0.0.1:{port}/{marker}", {{timeout=1}})
    if not reply then error("fixture " .. err.kind .. " {marker}") end
    return reply:text()
end)'''
    with tempfile.TemporaryDirectory() as scratch:
        node = Node(binary, Path(scratch), "verify", env={
            "RUST_LOG": "lua=info,warn",
            "NEOCLOUD_TRACE_ENDPOINT": "http://127.0.0.1:4318/v1/traces",
            "NEOCLOUD_TRACE_BRIDGE": str(int(bridge)),
            "OTEL_SERVICE_NAME": service,
            "OTEL_BSP_SCHEDULE_DELAY": "100",
        })
        try:
            node.start()
            deployed = node.deploy("diag-work", {"main.luau": source}, apis=["neocloud:http", "@neoc/http", "@neoc/tracing"])
            assert deployed.status == 201, deployed.data
            reply = node.app("diag-work", "/" + marker, method="POST", data=marker, headers={"X-Test": marker})
            assert reply.status == 500 and "fixture timed_out" in reply.error, reply.data
        finally:
            node.dispose()
    deadline = time.monotonic() + 30
    while True:
        traces = export(folder, service, start)
        if traces or time.monotonic() >= deadline:
            break
        time.sleep(1)
    assert len(traces) == 1, traces
    spans = traces[0]["spans"]
    names = {span["operationName"] for span in spans}
    assert {"app.request", "vm.handler", "http.fetch"} <= names, names
    assert ("bridge.call" in names) == bridge, names
    allowed = {"neoc_perf", "neoc_bridge"} if bridge else {"neoc_perf"}
    for span in spans:
        tags = {item["key"]: item["value"] for item in span["tags"]}
        assert tags.get("target") in allowed, span
        if span["operationName"] == "app.request":
            assert str(tags["http.response.status_code"]) == "500", span
    with gzip.open(folder / "traces.ndjson.gz", "rt") as archive:
        assert marker not in archive.read(), "private fixture data entered OTLP"
    write_timeline(folder, traces)
    (folder / "diagnostics.md").write_text(summarize(traces))
    print(f"Verified {len(spans)} spans for {service} (bridge={bridge}). {folder}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("new_folder", type=Path)
    args = parser.parse_args()
    args.new_folder.mkdir(parents=True)
    with ThreadingHTTPServer(("127.0.0.1", 0), SlowUpstream) as upstream:
        Thread(target=upstream.serve_forever, daemon=True).start()
        try:
            for enabled in (False, True):
                verify(args.binary.resolve(), args.new_folder / ("bridge" if enabled else "phases"), enabled, upstream.server_port)
        finally:
            upstream.shutdown()

"""Verify an ordinary neoc process against the loopback collector and Jaeger."""
import argparse
from datetime import datetime, timezone
import gzip
import json
import os
from pathlib import Path
import subprocess
import time
import uuid

from report import export, summarize, write_timeline


def verify(binary, folder):
    folder.mkdir(parents=True)
    marker = "private-" + uuid.uuid4().hex
    start = datetime.now(timezone.utc).isoformat()
    script = folder / (marker + ".luau")
    script.write_text(f'''
local trace = require("@neoc/tracing")
trace.span("{marker}", {{private = "{marker}"}}):in_scope(function() return 1 end)
require("@neoc/task").wait(.001)
print(_NEOC_ARGS[1])
if _NEOC_ARGS[2] == "fail" then error("{marker}") end
''')
    for bridge, fail in ((False, False), (True, True)):
        service = "neoc-cli-" + uuid.uuid4().hex
        out = folder / ("bridge" if bridge else "phases")
        out.mkdir()
        command = [str(binary), "run", "--allow", "@neoc/task,@neoc/tracing", str(script), marker,
                   "fail" if fail else "pass"]
        env = os.environ.copy()
        env.pop("NEOC_TRACE_ENDPOINT", None)
        baseline = subprocess.run(command, env=env, capture_output=True, timeout=30)
        env.update({"NEOC_TRACE_ENDPOINT": "http://127.0.0.1:4318/v1/traces", "OTEL_SERVICE_NAME": service,
                    "NEOC_TRACE_BRIDGE": str(int(bridge))})
        run = subprocess.run(command, env=env, capture_output=True, timeout=30)
        assert (run.returncode, run.stdout, run.stderr) == (baseline.returncode, baseline.stdout, baseline.stderr), run
        assert run.returncode == int(fail) and marker.encode() in run.stdout, run
        deadline = time.monotonic() + 35
        while True:
            traces = export(out, service, start)
            if traces or time.monotonic() >= deadline:
                break
            time.sleep(1)
        assert len(traces) == 1, traces
        spans = traces[0]["spans"]
        names = {s["operationName"] for s in spans}
        assert {"cli.run", "vm.execute", "vm.engine"} <= names, names
        assert ("bridge.call" in names) == bridge, names
        root = next(s for s in spans if s["operationName"] == "cli.run")
        tags = {i["key"]: i["value"] for i in root["tags"]}
        assert str(tags["process.exit.code"]) == str(int(fail)) and tags["mode"] == "file", root
        ids = {s["span_id"] for s in spans}
        assert all(s["parent_id"] in ids for s in spans if s is not root)
        for span in spans:
            if span is not root:
                tags = {i["key"]: i["value"] for i in span["tags"]}
                assert tags.get("target") in ({"neoc_perf", "neoc_bridge"} if bridge else {"neoc_perf"}), span
        with gzip.open(out / "traces.ndjson.gz", "rt") as archive:
            raw = archive.read()
            assert marker not in raw, "private data in trace"
            for line in raw.splitlines():
                for entry in json.loads(line)["result"].get("resourceSpans", []):
                    attrs = {i["key"]: i["value"] for i in entry["resource"].get("attributes", [])}
                    assert attrs.get("neoc.runtime.name") == {"stringValue": "neoc"}, attrs
                    assert attrs.get("service.name") == {"stringValue": service}, attrs
        write_timeline(out, traces)
        events = json.loads((out / "timeline.json").read_text())["traceEvents"]
        assert {e["name"] for e in events if e["ph"] == "X"} == names
        (out / "diagnostics.md").write_text(summarize(traces))
        print(f"Verified {len(spans)} spans for {service} (bridge={bridge}, exit={run.returncode}). {out}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("new_folder", type=Path)
    args = parser.parse_args()
    verify(args.binary.resolve(), args.new_folder)

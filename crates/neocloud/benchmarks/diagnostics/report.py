"""Export a bounded Jaeger v3 capture and summarize retained request and standalone CLI traces."""
import argparse
from collections import defaultdict
from datetime import datetime, timezone
import gzip
import json
import math
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import urlopen
from urllib.error import HTTPError


def export(folder, service, start):
    end = datetime.now(timezone.utc).isoformat()
    # Fetch long spans separately so a busy window of ordinary requests cannot crowd them out.
    temporary = folder / "traces.partial.gz"
    with gzip.open(temporary, "wt") as archive:
        for extra in ({"query.durationMin": "1s"}, {"query.attributes": json.dumps({"http.response.status_code": "500"})}, {}):
            query = urlencode({"query.serviceName": service, "query.startTimeMin": start,
                               "query.startTimeMax": end, "query.searchDepth": 500, **extra})
            try:
                response = urlopen("http://127.0.0.1:16686/api/v3/traces?" + query, timeout=60)
            except HTTPError as error:
                if error.code == 404:  # Jaeger returns 404 for a query with zero matching traces.
                    continue
                raise
            with response:
                for line in response:
                    packet = json.loads(line)
                    if "error" in packet:
                        raise ValueError(packet["error"])
                    archive.write(line.decode().rstrip() + "\n")
    temporary.replace(folder / "traces.ndjson.gz")
    return read_traces(folder)


def read_traces(folder):
    spans = defaultdict(dict)
    with gzip.open(folder / "traces.ndjson.gz", "rt") as archive:
        for line in archive:
            packet = json.loads(line)
            for resource in packet["result"].get("resourceSpans", []):
                for scope in resource.get("scopeSpans", []):
                    for span in scope.get("spans", []):
                        tags = [{"key": item["key"], "value": next(iter(item["value"].values()), None)}
                                for item in span.get("attributes", [])]
                        spans[span["traceId"]][span["spanId"]] = {
                            "operationName": span["name"], "tags": tags,
                            "start_ns": int(span["startTimeUnixNano"]), "span_id": span["spanId"],
                            "parent_id": span.get("parentSpanId", ""),
                            "duration": (int(span["endTimeUnixNano"]) - int(span["startTimeUnixNano"])) / 1000,
                        }
    return [{"traceID": key, "spans": list(value.values())} for key, value in spans.items()]


def write_timeline(folder, traces):
    """Give each retained request or CLI run a timeline track, selecting the slowest first."""
    def root_duration(trace):
        return max((s["duration"] for s in trace["spans"] if s["operationName"] in ("app.request", "cli.run")), default=0)

    events = []
    for lane, trace in enumerate(sorted(traces, key=root_duration, reverse=True)[:15], 1):
        spans = sorted(trace["spans"], key=lambda s: (s["start_ns"], -s["duration"]))
        root = next((s for s in spans if s["operationName"] in ("app.request", "cli.run")), None)
        if root is None:
            continue
        app = next((t["value"] for t in root["tags"] if t["key"] in ("app", "mode")), "?")
        track = {"pid": 1, "tid": lane}
        events.append({**track, "ph": "M", "name": "thread_name", "args": {"name": f"{app} {trace['traceID']}"}})
        for span in spans:
            fields = {t["key"]: t["value"] for t in span["tags"]}
            events.append({**track, "ph": "X", "name": span["operationName"], "cat": fields.get("target", ""),
                           "ts": span["start_ns"] / 1000, "dur": span["duration"],
                           "args": {**fields, "trace_id": trace["traceID"], "span_id": span["span_id"],
                                    "parent_id": span["parent_id"]}})
    (folder / "timeline.json").write_text(json.dumps({"traceEvents": events}, separators=(",", ":")))


def percentile(values, fraction):
    return sorted(values)[math.ceil(len(values) * fraction) - 1]


def summarize(traces):
    phases = defaultdict(list)
    requests = []
    applications = defaultdict(list)
    cli_runs = []
    for trace in traces:
        root = None
        wait = None
        handler_active = None
        children = []
        for span in trace["spans"]:
            tags = {tag["key"]: tag["value"] for tag in span["tags"]}
            phase = span["operationName"]
            if phase == "bridge.call":
                phase = f"{tags.get('module', '?')}.{tags.get('function', '?')}"
            wall_ms = span["duration"] / 1000
            busy_ms = int(tags["busy_ns"]) / 1e6 if "busy_ns" in tags else None
            phases[phase].append((wall_ms, busy_ms))
            if phase == "app.request":
                root = (wall_ms, tags.get("app", "?"), tags.get("http.response.status_code", "unfinished"))
                wait = int(tags["vm.turn_wait_us"]) / 1000 if "vm.turn_wait_us" in tags else None
                applications[root[1]].append((wall_ms, str(root[2]), wait))
            elif phase == "cli.run":
                cli_runs.append((wall_ms, tags.get("mode", "?"), tags.get("process.exit.code", "?"), trace["traceID"]))
            elif phase == "vm.handler":
                handler_active = busy_ms
            elif phase != "http.fetch":
                children.append((wall_ms, phase))
        if root:
            requests.append((*root, trace["traceID"], wait, handler_active, max(children, default=(0, "none"))))
    if not requests and not cli_runs:
        raise ValueError("No app.request or cli.run spans returned. Check the runtime, collector and service name.")
    title = "NeoCloud diagnostic capture" if requests else "neoc diagnostic capture"
    counts = []
    for count, kind in ((len(requests), "request"), (len(cli_runs), "CLI run")):
        if count:
            counts.append(f"{count} retained {kind}{'s' if count != 1 else ''}")
    result = [f"# {title}", "", ", ".join(counts) + " in the export. Percentiles describe this sampled capture.",
              "", "| Phase | Spans | Wall p95 (ms) | Active poll p95 (ms) |", "|---|---:|---:|---:|"]
    for phase, samples in sorted(phases.items()):
        busy = [b for _, b in samples if b is not None]
        time = f"{percentile(busy, .95):.3f}" if busy else "—"
        result.append(f"| {phase} | {len(samples)} | {percentile([w for w, _ in samples], .95):.3f} | {time} |")
    if cli_runs:
        result += ["", "## Slowest retained CLI runs", "", "| Mode | Exit code | Wall (ms) | Trace |",
                   "|---|---:|---:|---|"]
        for wall, mode, code, trace_id in sorted(cli_runs, reverse=True)[:15]:
            result.append(f"| {mode} | {code} | {wall:.3f} | [view trace](http://127.0.0.1:16686/trace/{trace_id}) |")
    if not requests:
        return "\n".join(result) + "\n"
    result += ["", "## Retained requests by app", "",
               "| App | Requests | HTTP 5xx | Wall p95 (ms) | Concurrent VM turn wait p95 (ms) |",
               "|---|---:|---:|---:|---:|"]
    for app, rows in sorted(applications.items()):
        waits = [wait for _, _, wait in rows if wait is not None]
        wait_p95 = f"{percentile(waits, .95):.3f}" if waits else "—"
        result.append(f"| {app} | {len(rows)} | {sum(status.startswith('5') for _, status, _ in rows)} | "
                      f"{percentile([wall for wall, _, _ in rows], .95):.3f} | "
                      f"{wait_p95} |")
    result += ["", "## Slowest retained requests", "", "| App | Status | Wall (ms) | VM turn wait (ms) | Handler active (ms) | Longest detailed span | Trace |",
               "|---|---:|---:|---:|---:|---|---|"]
    for wall, app, status, trace_id, wait, active, (duration, phase) in sorted(requests, key=lambda row: -row[0])[:15]:
        wait_ms = "—" if wait is None else f"{wait:.3f}"
        active_ms = "—" if active is None else f"{active:.3f}"
        result.append(f"| {app} | {status} | {wall:.3f} | {wait_ms} | {active_ms} | {phase} ({duration:.3f} ms) | "
                      f"[{trace_id}](http://127.0.0.1:16686/trace/{trace_id}) |")
    return "\n".join(result) + "\n"


def cgroup_report(folder):
    lines = []
    for before in sorted(folder.glob("*.before.cgroup")):
        trial = before.name.removesuffix(".before.cgroup")
        after = folder / (trial + ".after.cgroup")
        if not after.exists():
            continue
        def cpu(path):
            stat = path.read_text().split("[cpu.stat]\n", 1)[1].split("[", 1)[0]
            return dict((k, int(v)) for k, v in (row.split() for row in stat.splitlines() if row))
        old, new = cpu(before), cpu(after)
        def delta(key):
            return new[key] - old[key]
        lines.append(f"| {trial} | {delta('usage_usec') / 1e6:.3f} | {delta('nr_throttled')} | "
                     f"{delta('throttled_usec') / 1e6:.3f} |")
    if not lines:
        return ""
    return "\n".join(["", "## Runtime cgroup deltas", "", "| Trial | CPU seconds | Throttled periods | Throttled seconds |",
                      "|---|---:|---:|---:|", *lines, ""])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("service", nargs="?")
    parser.add_argument("start", nargs="?", help="RFC3339 start time, omit both arguments for an archived capture")
    args = parser.parse_args()
    if bool(args.service) != bool(args.start):
        parser.error("supply both a service and a start time to export from Jaeger")
    traces = export(args.folder, args.service, args.start) if args.service else read_traces(args.folder)
    write_timeline(args.folder, traces)
    (args.folder / "diagnostics.md").write_text(summarize(traces) + cgroup_report(args.folder))

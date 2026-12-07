"""Story 024: opt-in traces from each neoc entry point."""
from datetime import datetime, timezone
import json
from pathlib import Path
import shutil
import subprocess
import time
from uuid import uuid4

import pytest
import requests

from harness import target

DIAGNOSTICS = Path(__file__).resolve().parents[2] / "crates/neocloud/benchmarks/diagnostics"
JAEGER = "jaegertracing/jaeger:2.23.0@sha256:3823829974ccfc2485d2e48b165579091f32295022ae80ca49704e2f4834116e"


@pytest.fixture(scope="module")
def trace_receiver(tmp_path_factory):
    if not shutil.which("docker") or subprocess.run(["docker", "info"], capture_output=True).returncode:
        pytest.skip("The standalone trace check needs a Docker daemon to run its isolated Jaeger receiver")
    folder = tmp_path_factory.mktemp("cli-trace-receiver")
    config = folder / "jaeger.yaml"
    config.write_text((DIAGNOSTICS / "jaeger.yaml").read_text(encoding="utf-8").replace(
        "        endpoint: 0.0.0.0:4317",
        "        endpoint: 0.0.0.0:4317\n      http:\n        endpoint: 0.0.0.0:4318",
    ), encoding="utf-8")
    with requests.Session() as session:
        session.trust_env = False
        container = subprocess.check_output([
            "docker", "run", "-d", "--rm", "-p", "127.0.0.1::4318", "-p", "127.0.0.1::16686",
            "-v", f"{config}:/etc/neoc/jaeger.yaml:ro", JAEGER, "--config=/etc/neoc/jaeger.yaml",
        ], text=True).strip()
        try:
            published = {
                port: subprocess.check_output(["docker", "port", container, str(port)], text=True).strip()
                for port in (4318, 16686)
            }
            query = f"http://{published[16686]}"
            if target.is_docker():
                # Docker 29 dropped the top-level NetworkSettings.IPAddress: read it from the container's network
                address = subprocess.check_output([
                    "docker", "inspect", "--format", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}", container,
                ], text=True).strip()
                otlp = f"http://{address}:4318"
            else:
                otlp = f"http://{published[4318]}"
            end = time.monotonic() + 15
            while True:
                try:
                    session.get(query + "/api/v3/services", timeout=1).raise_for_status()
                    break
                except requests.RequestException:
                    if time.monotonic() >= end:
                        raise
                    time.sleep(0.1)
            yield session, query, otlp + "/v1/traces"
        finally:
            subprocess.run(["docker", "stop", "-t", "1", container], stdout=subprocess.DEVNULL, check=False)


@pytest.fixture
def run_mode(sandbox, mode):
    marker = "trace-private-" + uuid4().hex
    code = f"""
        local tracer = require("@neoc/tracing")
        tracer.span("{marker}", {{ payload = "{marker}" }}):in_scope(function() return 1 end)
        require("@neoc/task").wait(0.001)
        print("{marker}")
        if _NEOC_ARGS and _NEOC_ARGS[1] == "fail" then error("{marker}") end
    """
    params = {"env": {"NEOC_TRACE_ENDPOINT": None, "NEOC_TRACE_BRIDGE": None}}
    if mode == "eval":
        command = ["run", "--allow", "@neoc/tracing,@neoc/task", "-e", code]
    elif mode == "file":
        name = sandbox.write(marker + ".luau", code)
        command = ["run", "--allow", "@neoc/tracing,@neoc/task", name]
    elif mode == "package":
        package = sandbox.make_zip(marker + ".zip", {"main.luau": code})
        command = ["run", "--allow", "@neoc/tracing,@neoc/task", package]
    else:
        sandbox.write("compiled/main.luau", code)
        sandbox.write("compiled/neoc.json", '{"allow":["@neoc/tracing","@neoc/task"]}')
        binary = sandbox.path("compiled") / marker
        build = sandbox.neoc("compile", "compiled", "-o", binary)
        assert build.returncode == 0, build
        params["exe"] = binary
        command = []
    return sandbox, marker, command, params


@pytest.mark.story("neoc", "024", ac=8)
@pytest.mark.parametrize("mode", ("file", "eval", "package", "compiled"))
def test_opt_in_trace_records_execution_phase_duration_and_exit_without_script_values(trace_receiver, run_mode, mode):
    """Trace phases, durations and exit are available for four entry points with the bridge behind its separate switch."""
    session, query, otlp = trace_receiver
    sandbox, marker, command, params = run_mode
    for bridge in (False, True):
        service = "spec-neoc-" + uuid4().hex
        start = datetime.now(timezone.utc).isoformat()
        arguments = ["fail", marker] if bridge else ["pass", marker]  # every argument after the script is its own
        control = sandbox.neoc(*command, *arguments, **params)
        env = {"NEOC_TRACE_ENDPOINT": otlp, "NEOC_TRACE_BRIDGE": str(int(bridge)), "OTEL_SERVICE_NAME": service}
        actual = sandbox.neoc(*command, *arguments, **{**params, "env": env})
        assert (actual.returncode, actual.stdout, actual.stderr) == (control.returncode, control.stdout, control.stderr), actual
        assert actual.returncode == int(bridge) and marker in actual.stdout
        spans = []
        end = time.monotonic() + 8
        while not spans and time.monotonic() < end:
            result = session.get(query + "/api/v3/traces", params={
                "query.serviceName": service, "query.startTimeMin": start,
                "query.startTimeMax": datetime.now(timezone.utc).isoformat(), "query.searchDepth": 20,
            }, timeout=4)
            if result.status_code == 404:
                time.sleep(0.2)
                continue
            result.raise_for_status()
            assert marker not in result.text
            spans = [span for line in result.text.splitlines()
                     for resource in json.loads(line)["result"]["resourceSpans"]
                     for scope in resource["scopeSpans"] for span in scope["spans"]]
        names = {span["name"] for span in spans}
        assert {"cli.run", "vm.execute", "vm.engine"} <= names
        assert ("bridge.call" in names) == bridge
        root, = (span for span in spans if span["name"] == "cli.run")
        tags = {item["key"]: item["value"] for item in root["attributes"]}
        assert tags["mode"] == {"stringValue": mode}
        assert int(tags["process.exit.code"]["intValue"]) == int(bridge)
        assert all(int(span["endTimeUnixNano"]) >= int(span["startTimeUnixNano"]) for span in spans)
        assert int(root["endTimeUnixNano"]) > int(root["startTimeUnixNano"])

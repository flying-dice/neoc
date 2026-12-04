# Debugging NeoCloud under load

Use k6 to find the app and percentile that changed. Replay that workload with tracing to see where individual requests spent time. When a span spends substantial time executing, sample native stacks to see which code consumed CPU. Go uses the same split between execution tracing and CPU profiling. [Go diagnostics](https://go.dev/doc/diagnostics)

## Install and open

From the repository root on macOS or Linux with Rust and Docker Compose installed, run

```sh
diag=crates/neocloud/benchmarks/diagnostics
"$diag/setup.sh"
```

Setup installs Samply and the Perfetto trace processor if needed, builds optimized binaries with line information under `target/profiling`, and starts a local collector and Jaeger. The mixed and neighbour replays also require the Docker CPU allocation and tools listed in the [benchmark guide](../openresty/README.md).

For a node you launch yourself, prefix its usual command with the following environment settings. Open the Jaeger UI, choose the service, then select **Find Traces**. Both published ports bind to loopback. The node exports asynchronously when the endpoint is configured. App names and deployment revisions are visible in captures. [Local Jaeger](http://127.0.0.1:16686/)

```sh
OTEL_SERVICE_NAME=neoc-local \
NEOCLOUD_TRACE_ENDPOINT=http://127.0.0.1:4318/v1/traces \
target/profiling/neocloud serve
```

## Reproduce a slow request

```sh
BENCH_HTTP_CONCURRENCY=8 "$diag/capture.sh" mixed
"$diag/capture.sh" cpu
"$diag/capture.sh" io
```

The latter runs exercise healthy traffic across ten apps and then introduce a noisy neighbour. The harness keeps the runtime containers at two vCPUs and 2 GiB. Each invocation creates a new service name and prints its capture directory. Set `BENCH_RESULTS` to an empty directory to choose the destination. In GitHub Actions, dispatch **NeoCloud performance** on `main` with mode `diagnose` to capture the mixed workload on the dedicated runner. Download the artifact for the raw data and report. Jaeger links in a downloaded report refer to the machine that ran the capture and require its in-memory store to be available.

| Evidence | How to read it |
| --- | --- |
| k6 trials and workload report | Use the complete load-generator population for service latency, failures and throughput. Use normal uninstrumented runs for comparisons with OpenResty. |
| `diagnostics.md` | Start with the slowest retained request for the affected app. Open its Jaeger waterfall. Parent and child times overlap. Adding the rows double-counts time. |
| `timeline.json` | Open this file in [Perfetto](https://ui.perfetto.dev/) to inspect the slowest 15 requests after the runner or collector has stopped. Each track represents one request. Select a slice for its timing, trace and parent IDs. |
| `traces.ndjson.gz` | Raw Jaeger v3 responses with trace IDs and parent span IDs. The exporter queries long traces, HTTP 500s and a general sample separately, with a depth of 500 per query. A trace can appear in multiple query responses. The report deduplicates spans. |
| `*.before.cgroup` and `*.after.cgroup` | Each pair brackets one trial for one runtime. Inspect changes in CPU usage, throttled periods and time, memory events, pressure and I/O. Counter deltas include runtime activity between snapshots. |
| `capture.txt` | The service name, start time and workload exit status identify the recording, including failed benchmark runs. |

To regenerate the Markdown report and Perfetto timeline from a downloaded artifact, run `python3 "$diag/report.py" /path/to/capture`. This reads the saved archive locally. To query the slowest requests directly, run the following from the capture directory. Setup puts the Perfetto launcher under `~/.local/bin` when the command is missing. [Perfetto trace formats and SQL tables](https://perfetto.dev/docs/getting-started/other-formats)

```sh
trace_processor query timeline.json \
  'SELECT name, round(max(dur)/1e6, 1) AS max_ms FROM slice GROUP BY name ORDER BY max_ms DESC'
```

The local collector selects standalone CLI captures by runtime identity. For NeoCloud it keeps error traces, traces taking at least 100 ms, and a 1% reference sample, subject to bounded queues. Its tail decision window is six seconds and it holds up to 25,000 pending traces. Jaeger retains up to 5,000 traces in memory. Once archived, the report and raw traces survive a restart. Under load, exporter drops, the decision window, eviction and the query bounds can all reduce coverage. Use these captures for diagnosis. [OpenTelemetry tail sampling](https://github.com/open-telemetry/opentelemetry-collector-contrib/tree/main/processor/tailsamplingprocessor)

## Read the waterfall

- `app.request` covers the loaded application's response path, after routing and incoming body collection. It carries the app, revision and response status. A 5xx marks the trace as an error.
- `vm.admission` times acquisition of the VM admission gate. With concurrent HTTP execution, `vm.turn_wait_us` totals the intervals between an unsuccessful attempt to acquire a VM turn and its next successful poll or cancellation. This includes executor scheduling delay. `vm.contended_turns` counts those intervals.
- `vm.handler`, `sql.query` and `cache.command` locate time in the handler and selected dependencies. On DynamoDB, expand `http.fetch`. Check whether the client used a pooled socket, opened a new connection, waited for TLS or response headers, or spent time subsequently reading the body. `http.dns_tcp` groups resolution and TCP connection. The spans contain no URLs, request bodies, headers or SQL text.
- **Active poll** measures time while a span was entered. It can include nested work, blocking calls and OS preemption. A large difference between wall time and active time points to time awaiting a later poll. CPU samples and cgroup counters help distinguish scheduling pressure from upstream delays.
- Set `NEOCLOUD_TRACE_BRIDGE=1` on the traced node or capture command for per-binding spans carrying the module and function names. This can produce a span for each traced host call. Start with a short replay. The OpenResty side supplies k6 and cgroup controls.

## Native CPU profiles and debugger

Launch the command under Samply to record its process and threads. The capture directory must be new. For a server, drive your workload from another terminal, then shut down the server to finalize the profile. On Linux the host must permit perf events. [Samply](https://github.com/mstange/samply)

```sh
"$diag/cpu.sh" /tmp/neoc-hash-profile target/profiling/neoc run --allow lib:hash -e \
  'local h=require("lib:hash").Hasher.new("sha256"); local s=string.rep("x",65536); for i=1,100000 do h:update(s) end'
samply load /tmp/neoc-hash-profile/cpu.json.gz
```

Inspect the call tree by thread and retain the symbol sidecar with the profile. Native samples can resolve Rust bindings and the Luau interpreter. Individual Luau source lines require separate script-level instrumentation. To inspect a native crash or stop on a Rust function on macOS, launch the same binary under LLDB. Linux users with GDB can use `rust-gdb`.

```sh
rust-lldb -- target/profiling/neocloud serve
# At the LLDB prompt
breakpoint set -r 'neocloud_api::serve::respond'
run
thread backtrace all
```

## Retained native allocations on macOS

Run a reproducer to completion under the system allocator tools. The capture contains the process footprint and peak, a heap summary, and a memory graph you can reopen in Xcode or read with `heap`. The graph records the heap at exit. Allocation churn that was freed earlier requires a time-series allocation recording. The snapshot suppresses allocation contents.

```sh
"$diag/heap-macos.sh" /tmp/neoc-heap target/profiling/neoc run --allow lib:hash -e \
  'local h=require("lib:hash").Hasher.new("sha256"); for i=1,1000 do h:update(string.rep("x",65536)) end'
cat /tmp/neoc-heap/heap.txt
```

## Capture troubleshooting

If the report has no requests, first check the service name in `capture.txt`, verify the image contains the instrumented binary, then inspect the collector and Jaeger logs. The collector accepts OTLP HTTP at `/v1/traces`. Containers in the diagnostic network use `collector:4318`. SDK queue pressure can drop spans before tail sampling. Both tools and the host compete for resources during a diagnostic replay.

```sh
docker compose -f "$diag/compose.yaml" logs --tail=40
curl -fsS http://127.0.0.1:16686/api/v3/services
docker compose -f "$diag/compose.yaml" down
```

To verify the exporter after changing instrumentation, start the stack, then run the controlled timeout fixture using the repository's spec Python environment. It checks bridge mode both ways and verifies a private marker in the URL, headers, payload and script-defined span stays out of the archive.

```sh
PYTHONPATH=spec spec/.venv/bin/python -B "$diag/verify.py" target/profiling/neocloud /tmp/neoc-trace-verification
```

## Standalone neoc

The CLI uses the same collector, export allowlist and report. Use `NEOC_TRACE_ENDPOINT` on a script process and optionally `NEOC_TRACE_BRIDGE=1`. Select its service (default `neoc`) in Jaeger. The report recognizes `cli.run` roots, shows mode, exit code and runtime phases, and includes these runs in the Perfetto timeline. The verifier compares stdout, stderr and exit status against ordinary CLI execution and checks that a private marker stays out of the raw trace.

```sh
python3 -B "$diag/verify_cli.py" target/profiling/neoc /tmp/neoc-cli-verification
```

To capture your own command, pass its executable and arguments directly. The capture uses a unique service name, saves the archive and timeline, and returns the command’s exit status if it fails. Use `BENCH_RESULTS` to choose an empty destination directory. A collector already running with the previous sampling policy needs one restart with `docker compose -f "$diag/compose.yaml" restart collector`. [Standalone CLI examples](../../../neoc/README.md#profile-a-standalone-run)

```sh
"$diag/capture.sh" cli target/profiling/neoc run -e 'print(2 + 2)'
```

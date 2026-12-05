import http from "k6/http";
import exec from "k6/execution";
import { Counter, Trend } from "k6/metrics";

const cases = ["http", "json", "projection", "postgres", "redis", "dynamo"];
const modes = ["http", "postgres", "redis", "dynamo"];
const payload = JSON.stringify({ value: 21, pad: "x".repeat(1000) });
const runtime = __ENV.RUNTIME;
const mode = __ENV.MODE;
const workload = __ENV.WORKLOAD;
const duration = Number(__ENV.DURATION);
const vus = Number(mode === "rate" ? __ENV.RATE_VUS : __ENV.VUS);
const rate = Number(__ENV.RATE);
const succeeded = new Counter("successful_responses");
const failed = new Counter("invalid_responses");
const overall = new Trend("benchmark_latency", true);
const latencies = {};
for (const name of cases) latencies[name] = new Trend(name + "_latency", true);

export const options = {
  scenarios: {
    benchmark: mode === "rate"
      ? { executor: "constant-arrival-rate", duration: duration + "s", rate, timeUnit: "1s", preAllocatedVUs: vus, gracefulStop: "5s" }
      : { executor: "constant-vus", duration: duration + "s", vus, gracefulStop: "5s" },
  },
  summaryTrendStats: ["med", "p(95)", "p(99)", "max"],
  thresholds: { invalid_responses: ["count==0"] },
};

function request(name) {
  const app = name === "json" || name === "projection" ? "http" : name;
  const path = name === "projection" ? "/upstream-json" : "/";
  const url = "http://" + runtime + ":8080/apps/bench-" + app + path;
  const res = name === "json"
    ? http.post(url, payload, { headers: { "Content-Type": "application/json" }, timeout: "4s" })
    : http.get(url, { timeout: "4s" });
  const expected = { json: 1042, projection: "bench-42:ready" }[name] ?? "ready";
  let valid = false;
  if (res.status === 200) {
    try {
      const body = res.json();
      valid = Object.keys(body).length === 1 && body.value === expected;
    } catch (_) { }
  }
  return { res, valid };
}

export function setup() {
  const warm = workload === "mixed" ? cases : [workload];
  for (let pass = 0; pass < 8; pass++) {
    for (const name of warm) {
      const { res, valid } = request(name);
      if (!valid) throw new Error(name + " preflight: " + res.status + " " + res.body);
    }
  }
}

let loggedFailure = false;

export default function () {
  const iteration = exec.scenario.iterationInTest;
  let name = workload;
  if (name === "mixed") {
    name = modes[iteration % modes.length];
    if (name === "http") name = ["http", "json", "projection"][Math.floor(iteration / modes.length) % 3];
  }
  const { res, valid } = request(name);
  if (!valid && !loggedFailure) {
    loggedFailure = true;
    console.warn(`${name} validation failed: status=${res.status} error=${res.error_code} body=${(res.body || "").slice(0, 160)}`);
  }
  succeeded.add(valid ? 1 : 0);
  failed.add(valid ? 0 : 1);
  overall.add(res.timings.duration);
  latencies[name].add(res.timings.duration);
}

export function handleSummary({ metrics }) {
  const count = (name) => metrics[name]?.values.count ?? 0;
  const latency = (name) => metrics[name]?.values ?? null;
  const result = {
    runtime, mode, workload, duration, vus, rate: mode === "rate" ? rate : null,
    http_concurrency: Number(__ENV.HTTP_CONCURRENCY || 1),
    neo_json_mode: __ENV.NEO_JSON_MODE || "select",
    openresty_json_mode: __ENV.OPENRESTY_JSON_MODE || "full",
    successful_rps: count("successful_responses") / duration,
    invalid: count("invalid_responses"),
    dropped: count("dropped_iterations"),
    latency: latency("benchmark_latency"),
    per_case: Object.fromEntries(Object.keys(latencies).map((name) => [name, latency(name + "_latency")])),
  };
  const content = JSON.stringify(result, null, 2) + "\n";
  return { stdout: content, ["/out/" + __ENV.FILE]: content };
}

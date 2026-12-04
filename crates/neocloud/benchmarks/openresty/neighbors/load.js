import http from "k6/http";
import exec from "k6/execution";
import { Counter, Trend } from "k6/metrics";

const runtime = __ENV.RUNTIME;
const profile = __ENV.PROFILE;
const operationUnderLoad = __ENV.NOISE_OPERATION || "cpu";
const openrestyTopology = __ENV.OPENRESTY_TOPOLOGY || "shared";
const rate = Number(__ENV.RATE);
const seconds = Number(__ENV.DURATION);
const seed = Number(__ENV.SEED);
const noiseVus = Number(__ENV.NOISE_VUS);
const foregroundVus = Number(__ENV.FOREGROUND_VUS);
const apps = Array.from({ length: 10 }, (_, i) => "tenant" + String(i + 1).padStart(2, "0"));
const noisyApp = apps[9];
const weights = [4, 4, 3, 3, 3, 2, 2, 2, 2, 2];
const choices = apps.flatMap((app, i) => Array(weights[i]).fill(app));
const payload = JSON.stringify({ value: 21, pad: "x".repeat(1000) });
const expectedDigest = "oGwmy6yLgHBPQgIi2uVli4j/LalnAtEu96QiPpNh98E=";
const expectedValues = { status: "ready", cache: "ready", json: 1042, cpu: expectedDigest, io: "upstream-ready" };

function metrics(prefix) {
  return {
    latency: new Trend(prefix + "_latency", true),
    total: new Counter(prefix + "_total"),
    errors: new Counter(prefix + "_errors"),
  };
}

const perApp = Object.fromEntries(apps.map((app) => [app, metrics(app)]));
const neighbours = metrics("neighbours");
const foreground = metrics("foreground_all");
const noise = metrics("noise");

const scenarios = {
  foreground: {
    executor: "constant-arrival-rate", exec: "traffic", rate, timeUnit: "1s",
    duration: seconds + "s", preAllocatedVUs: foregroundVus, gracefulStop: "5s",
  },
};
if (profile === "noisy") {
  scenarios.noisy = {
    executor: "constant-vus", exec: "loadNeighbour", vus: noiseVus,
    duration: seconds + "s", gracefulStop: "5s",
  };
}
export const options = { scenarios, summaryTrendStats: ["med", "p(95)", "p(99)"] };

// A deterministic app and operation for each arrival. Changing the round seed
// changes the sequence while keeping each matched trial repeatable.
function randomBits(iteration, salt) {
  let n = (seed ^ Math.imul(iteration + 1, 0x9e3779b1) ^ salt) >>> 0;
  n = Math.imul(n ^ (n >>> 16), 0x85ebca6b);
  n = Math.imul(n ^ (n >>> 13), 0xc2b2ae35);
  return (n ^ (n >>> 16)) >>> 0;
}

function request(app, operation) {
  const url = "http://" + runtime + ":8080/apps/" + app + "/" + operation;
  const res = operation === "json"
    ? http.post(url, payload, { headers: { "Content-Type": "application/json" }, timeout: "3s" })
    : http.get(url, { timeout: operation === "cpu" ? "5s" : "3s" });
  const value = expectedValues[operation];
  let valid = false;
  if (res.status === 200) {
    try {
      const data = res.json();
      valid = data.app === app && data.value === value;
    } catch (_) {}
  }
  return { res, valid };
}

export function setup() {
  for (let pass = 0; pass < 2; pass++) {
    for (const app of apps) {
      for (const operation of ["status", "json", "cache"]) {
        const { res, valid } = request(app, operation);
        if (!valid) throw new Error(app + "/" + operation + " preflight: " + res.status + " " + res.body);
        if (runtime === "openresty" && openrestyTopology === "isolated" && res.headers["X-Bench-App-Pool"] !== app) {
          throw new Error(app + "/" + operation + " reached the wrong OpenResty app pool");
        }
      }
    }
  }
  const { res, valid } = request(noisyApp, operationUnderLoad);
  if (!valid) throw new Error(noisyApp + "/" + operationUnderLoad + " preflight: " + res.status + " " + res.body);
}

function record(metrics, result) {
  metrics.total.add(1);
  metrics.errors.add(result.valid ? 0 : 1);
  metrics.latency.add(result.res.timings.duration);
}

export function traffic() {
  const iteration = exec.scenario.iterationInTest;
  const app = choices[randomBits(iteration, 0x5ca1b9cf) % choices.length];
  const roll = randomBits(iteration, 0xb6a2da31) % 100;
  const operation = roll < 45 ? "status" : roll < 80 ? "json" : "cache";
  const result = request(app, operation);
  record(perApp[app], result);
  record(foreground, result);
  if (app !== noisyApp) record(neighbours, result);
}

export function loadNeighbour() {
  record(noise, request(noisyApp, operationUnderLoad));
}

export function handleSummary({ metrics }) {
  const count = (name) => metrics[name]?.values.count ?? 0;
  const summary = (prefix) => ({
    total: count(prefix + "_total"),
    errors: count(prefix + "_errors"),
    latency: metrics[prefix + "_latency"]?.values ?? null,
  });
  const result = {
    runtime, profile, rate, seconds, seed, foreground_vus: foregroundVus,
    noise_operation: operationUnderLoad,
    openresty_topology: openrestyTopology,
    noise_vus: profile === "noisy" ? noiseVus : 0,
    dropped: count("dropped_iterations"),
    foreground: summary("foreground_all"),
    neighbours: summary("neighbours"),
    noise: summary("noise"),
    per_app: Object.fromEntries(apps.map((app) => [app, summary(app)])),
  };
  return { ["/out/" + __ENV.FILE]: JSON.stringify(result, null, 2) + "\n" };
}

import { ApiError, setTransport, type Transport } from "$lib/data/client";
import * as f from "./fixtures";

/**
 * The control API, faked: what a page's data layer talks to in Storybook. No network.
 * "ready" has data, "empty" has none, "loading" never answers, "error" fails every call, "malformed" answers every call with
 * something that is not the control API (an HTML page, as a proxy in front of the wrong host would).
 * The module-grant scenarios: "none-granted" and "pending" start with some declared modules off, "toggle-failing" refuses every
 * grant change, "held" has a release waiting for approval, "accept-failing" refuses to accept it, "deploy-pending" answers a
 * deploy with modules still to grant, "held-rollback" has a rollback waiting for approval.
 */
export type Scenario = "ready" | "empty" | "loading" | "error" | "malformed" | "none-granted" | "pending" | "toggle-failing" | "held" | "accept-failing" | "deploy-pending" | "held-rollback" | "slow-save";

export function mockTransport(scenario: Scenario = "ready"): Transport {
  const empty = scenario === "empty";
  const start = scenario === "none-granted" ? f.noneGranted : scenario === "pending" ? f.somePending : f.allGranted;
  // the app's grants live here, so a switch toggled in a story stays toggled
  let granted = [...start.granted];
  const declared = start.declared;
  const view = () => f.grantsOf(granted, declared);
  let accepted = false;
  let rolledBack = false;
  let savedVars: Record<string, string> | undefined;
  return async (path, init) => {
    if (scenario === "loading") return new Promise(() => {});
    if (scenario === "malformed") return "<!doctype html><title>502 Bad Gateway</title>";
    if (scenario === "error") throw new ApiError(500, "Postgres is unreachable: connection refused");
    const method = init.method ?? "GET";
    const url = new URL(path, "http://mock");
    const p = url.pathname;
    const app = /^\/api\/apps\/([^/]+)/.exec(p)?.[1];
    const rest = app ? p.slice(`/api/apps/${app}`.length) : "";

    if (p === "/api/cluster") return f.cluster;
    if (p === "/api/projects") return { projects: empty ? [] : f.projects };
    if (p === "/api/templates") return { templates: f.templates };
    if (p === "/api/sources") return { kinds: f.kinds };
    if (p === "/api/platform") return f.platform;
    if (p.startsWith("/api/adapters")) return method === "GET" ? { adapters: empty ? [] : f.adapters } : {};
    if (!app) throw new ApiError(404, `no route ${p}`);

    if (rest.endsWith("/init")) return {};
    if (rest === "/deployments" && method === "GET") {
      const saved = savedVars && [{ ...f.revisions[0]!, id: f.savedRevision, label: "variables changed" }, ...f.revisions.map((r) => ({ ...r, active: false }))];
      return { revisions: empty ? [] : saved ?? (scenario === "held-rollback" && !rolledBack ? f.heldRevisions : f.revisions) };
    }
    if (rest === "/deployments" && scenario === "slow-save") {
      await new Promise((done) => setTimeout(done, 400));
      savedVars = (init.json as { vars: Record<string, string> }).vars;
      return { revision: f.savedRevision, granted, pending: [] };
    }
    if (rest === "/deployments") return { revision: "c0ffee123456", granted, pending: scenario === "deploy-pending" ? ["neocloud:kv", "@neoc/http"] : [] };
    if (rest.startsWith("/deployments/")) return savedVars && rest.endsWith(f.savedRevision) ? { revision: f.savedRevision, bundle: { ...f.bundle, vars: savedVars } } : { revision: rest.slice("/deployments/".length), bundle: f.bundle };
    if (rest === "/rollback") {
      rolledBack = (init.json as { accept?: boolean } | undefined)?.accept === true;
      return { held: scenario === "held-rollback" && !rolledBack, extra: ["@neoc/http", "neocloud:queue"] };
    }
    if (rest === "/grants-history") return { history: empty ? [] : f.grantHistory };
    if (rest === "/secrets" && method === "GET") return { secrets: empty ? [] : ["API_KEY", "SMTP_PASSWORD"] };
    if (rest.startsWith("/secrets/")) return {};
    if (rest === "/kv") {
      const prefix = url.searchParams.get("prefix") ?? "";
      return { entries: empty ? [] : f.kvEntries.filter((e) => e.key.startsWith(prefix)) };
    }
    if (rest === "/sql") {
      const sql = String((init.json as { sql?: string } | undefined)?.sql ?? "");
      if (sql.includes("pg_class")) return { rows: empty ? [] : f.sqlTables };
      return { rows: empty ? [] : f.sqlRows };
    }
    if (rest === "/queues") return empty ? { adapter: "postgres", pending: {}, dead_letters: [] } : f.queueSnapshot;
    if (rest.endsWith("/messages")) return { id: 42 };
    if (rest === "/dead-letters/redrive") return { redriven: 2 };
    if (rest === "/logs") {
      const after = Number(url.searchParams.get("after") ?? 0);
      return { lines: empty ? [] : f.logLines.filter((l) => l.id > after) };
    }
    if (rest === "/invoke") {
      return { status: 200, node: "node-a", headers: { "content-type": "application/json" }, body: JSON.stringify({ ok: true, notes: 128 }) };
    }
    if (rest === "/grants" || rest.startsWith("/grants/")) {
      if (method === "GET") return view();
      if (scenario === "toggle-failing") throw new ApiError(500, "Could not save the grant: Postgres is unreachable");
      const module = decodeURIComponent(rest.slice("/grants/".length));
      const modules = (init.json as { modules?: string[] } | undefined)?.modules ?? [];
      if (rest === "/grants" && method === "PUT") granted = [...modules];
      else if (rest === "/grants") granted = [...new Set([...granted, ...modules])];
      else if (method === "DELETE") granted = granted.filter((m) => m !== module);
      else granted = [...new Set([...granted, module])];
      return view();
    }
    if (rest === "/source" && method === "GET") {
      if (empty) throw new ApiError(404, "not in the catalog");
      if (scenario === "held" || scenario === "accept-failing") {
        return accepted ? f.catalog : f.heldCatalog;
      }
      return f.catalog;
    }
    if (rest.endsWith("/accept")) {
      if (scenario === "accept-failing") throw new ApiError(500, "Could not grant the release's modules: Postgres is unreachable");
      accepted = true;
      return { revision: "5eed00112233" };
    }
    if (rest.startsWith("/source/releases/") && (scenario === "held" || scenario === "accept-failing") && !accepted) {
      return { needs_approval: true, extra: ["@neoc/http", "neocloud:queue"] };
    }
    if (rest.startsWith("/source")) return {};
    throw new ApiError(404, `no route ${p}`);
  };
}

/** For a story's `beforeEach`: the fake API before the page renders, the network back after. */
export const mockBefore = (scenario: Scenario = "ready") => () => {
  setTransport(mockTransport(scenario));
  return () => setTransport(null);
};

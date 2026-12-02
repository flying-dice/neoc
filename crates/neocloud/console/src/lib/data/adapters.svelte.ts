import { api, apiPath } from "./client";
import { poll } from "./poll.svelte";
import { useTask } from "./task.svelte";
import type { Adapter, NewAdapter } from "$lib/types";

/** The adapters page: the installed adapters, and installing, toggling and removing them. */
export function adaptersData() {
  const adapters = poll<{ adapters: Adapter[] }>(() => "/api/adapters", 5000, { adapters: "array" });
  const task = useTask();
  const run = async (work: () => Promise<unknown>) => (await task.run(async () => { await work(); await adapters.reload(); }));
  return {
    get adapters() { return adapters.data?.adapters ?? []; },
    get error() { return task.failure ?? adapters.error; },
    get busy() { return task.busy; },
    install: (adapter: NewAdapter) => run(async () => {
      let config: unknown;
      try { config = JSON.parse(adapter.config); } catch { throw new Error("The config is not valid JSON."); }
      await api("/api/adapters", {
        method: "POST",
        json: { name: adapter.name, port: "telemetry", source: adapter.source, config, grants: adapter.grants.split(",").map((g) => g.trim()).filter(Boolean) },
      });
    }),
    toggle: (a: Adapter) => run(() => api(apiPath`/api/adapters/${a.name}/${a.active ? "deactivate" : "activate"}`, { method: "POST" })),
    remove: (a: Adapter) => run(() => api(apiPath`/api/adapters/${a.name}`, { method: "DELETE" })),
  };
}

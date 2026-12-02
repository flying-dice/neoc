import { activeApp } from "./active.svelte";
import { api, apiPath } from "./client";
import { poll } from "./poll.svelte";
import { useTask } from "./task.svelte";
import { bindingsOf, glanceOf, resourcesOf } from "./bundle";
import type { InvokeResult, Project } from "$lib/types";

/** The project overview: the live revision, what it owns and binds, and sending it a test request. */
export function overviewData(app: () => string) {
  const live = activeApp(app);
  const projects = poll<{ projects: Project[] }>(() => "/api/projects", 5000, { projects: "array" });
  const project = $derived(projects.data?.projects.find((p) => p.name === app()));
  const resources = $derived(resourcesOf(live.bundle));
  const bindings = $derived(bindingsOf(live.bundle, app()));
  const glance = $derived(glanceOf(live.bundle, project));

  const form = $state({ method: "GET", path: "/", body: "" });
  const state = $state({ result: undefined as InvokeResult | undefined });
  const task = useTask();
  const invoke = () => task.run(async () => {
    const started = performance.now();
    const r = await api<Omit<InvokeResult, "ms">>(
      apiPath`/api/apps/${app()}/invoke`,
      { method: "POST", json: { method: form.method, path: form.path, body: form.body || undefined, headers: form.body ? { "content-type": "application/json" } : {} } },
      { status: "number", body: "string", headers: "object" },
    );
    state.result = { ...r, ms: Math.round(performance.now() - started) };
  });

  return {
    form,
    state,
    invoke,
    get failure() { return task.failure; },
    get origin() { return window.location.origin; },
    get active() { return live.active; },
    get loading() { return live.loading; },
    get bundleLoading() { return !live.bundle && live.loading; },
    get error() { return live.error; },
    get sourceLocation() { return project?.source?.location; },
    get resources() { return resources; },
    get bindings() { return bindings; },
    get glance() { return glance; },
  };
}

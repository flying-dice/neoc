import { activeApp } from "./active.svelte";
import { ApiError, api, apiPath } from "./client";
import { poll } from "./poll.svelte";
import { navigate } from "./route.svelte";
import { useTask } from "./task.svelte";
import { bindingsOf, glanceOf, projectRows, resourcesOf } from "./bundle";
import { projectsHref } from "$lib/links";
import type { InvokeResult, Project } from "$lib/types";

/** The project overview: the live revision, its exports and resource allowlist, and sending it a test request. */
export function overviewData(app: () => string) {
  const live = activeApp(app);
  const projects = poll<{ projects: Project[] }>(() => "/api/projects", 5000, { projects: "array" });
  const project = $derived(projectRows(projects.data?.projects)?.find((p) => p.app === app()));
  const resources = $derived(resourcesOf(live.bundle));
  const allowlist = $derived(live.bundle?.resource_allowlist ?? []);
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

  // deleting the app: the node refuses (409) while another app has an exact reference to a shared resource; `force` deletes anyway
  const removing = useTask();
  const refusal = $state({ blocked: undefined as string | undefined });
  const removal = {
    get busy() { return removing.busy; },
    get failure() { return removing.failure; },
    get blocked() { return refusal.blocked; },
    reset() { refusal.blocked = undefined; removing.clear(); },
    async run(force: boolean) {
      refusal.blocked = undefined;
      const done = await removing.run(async () => {
        try {
          await api(apiPath`/api/apps/${app()}` + (force ? "?force=true" : ""), { method: "DELETE" });
        } catch (e) {
          if (e instanceof ApiError && e.status === 409) refusal.blocked = e.message;
          throw e;
        }
      });
      if (done) navigate(projectsHref);
    },
  };

  return {
    removal,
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
    get allowlist() { return allowlist; },
    get bindings() { return bindings; },
    get glance() { return glance; },
  };
}

import { toast } from "svelte-sonner";
import { activeApp } from "./active.svelte";
import { api, apiPath } from "./client";
import { deployBody } from "./deploy";
import { availableGroups, effectiveGranted, listedModules, moduleGroups, pendingModules } from "./grants";
import { useTask } from "./task.svelte";
import { poll } from "./poll.svelte";
import type { Grants } from "$lib/types";

/** The environment page: the revision's variables (edited, then deployed), the app's write-only secrets, and its module grants. */
export function environmentData(app: () => string) {
  const live = activeApp(app);
  const secrets = poll<{ secrets: string[] }>(() => apiPath`/api/apps/${app()}/secrets`, 10_000, { secrets: "array" });
  const grants = poll<Grants>(() => apiPath`/api/apps/${app()}/grants`, 10_000, { granted: "array", declared: "array", pending: "array", offered: "array" });
  /** Toggles the person made that the node has not confirmed yet: shown at once, dropped when the call answers. */
  const optimistic = $state<Record<string, boolean>>({});
  const granting = useTask();
  const state = $state({ vars: [] as [string, string][], base: undefined as string | undefined, dirty: false });
  const task = useTask();

  $effect(() => {
    if (live.bundle && live.active && live.active.id !== state.base && !state.dirty) {
      state.vars = Object.entries(live.bundle.vars);
      state.base = live.active.id;
    }
  });

  const on = $derived(effectiveGranted(grants.data?.granted ?? [], optimistic));
  const groups = $derived(grants.data ? moduleGroups(grants.data.offered, grants.data.declared, on) : []);
  const pending = $derived(pendingModules(grants.data?.declared ?? [], on));

  /** Run a grant change, confirmed by re-reading the grants; on failure the switches roll back and a toast says why. */
  async function changeGrants(modules: string[], enable: boolean, call: () => Promise<unknown>) {
    for (const module of modules) optimistic[module] = enable;
    const done = await granting.run(async () => {
      await call();
      await grants.reload();
    });
    for (const module of modules) delete optimistic[module];
    if (!done && granting.failure) toast.error(granting.failure);
  }

  return {
    state,
    get busy() { return task.busy; },
    get error() { return task.failure ?? granting.failure ?? live.error ?? secrets.error ?? grants.error; },
    get listed() { return listedModules(groups); },
    get available() { return availableGroups(groups); },
    get pending() { return pending; },
    get grantsLoaded() { return grants.data !== undefined; },
    get granting() { return granting.busy; },
    /** Grant or revoke one module. */
    toggleModule: (module: string, enable: boolean) => changeGrants([module], enable, () =>
      api(apiPath`/api/apps/${app()}/grants/${module}`, { method: enable ? "POST" : "DELETE" })),
    /** Grant every module the app declares that is still off. */
    grantRequested: () => {
      const modules = [...pending];
      return changeGrants(modules, true, () => api(apiPath`/api/apps/${app()}/grants`, { method: "POST", json: { modules } }));
    },
    get secrets() { return secrets.data?.secrets ?? []; },
    get canSave() { return Boolean(live.bundle); },
    editVar(index: number, pair: [string, string]) { state.vars[index] = pair; state.dirty = true; },
    removeVar(index: number) { state.vars.splice(index, 1); state.dirty = true; },
    addVar() { state.vars.push(["", ""]); state.dirty = true; },
    saveVars: () => task.run(async () => {
      const bundle = live.bundle;
      if (!bundle) return;
      const vars = Object.fromEntries(state.vars.filter(([k]) => k.trim()));
      await api(apiPath`/api/apps/${app()}/deployments`, { method: "POST", json: deployBody(bundle, "variables changed", { vars }) });
      state.dirty = false;
      await live.reload();
    }),
    setSecret: (name: string, value: string) => task.run(async () => {
      await api(apiPath`/api/apps/${app()}/secrets/${name}`, { method: "PUT", json: { value } });
      await secrets.reload();
    }),
    deleteSecret: (name: string) => task.run(async () => {
      await api(apiPath`/api/apps/${app()}/secrets/${name}`, { method: "DELETE" });
      await secrets.reload();
    }),
  };
}

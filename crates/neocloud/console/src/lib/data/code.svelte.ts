import { activeApp } from "./active.svelte";
import { api, apiPath } from "./client";
import { deployBody } from "./deploy";
import { useTask } from "./task.svelte";
import type { DeployResult } from "$lib/types";

/** The code page: a working copy of the live revision's files, edited in place and deployed as a new revision. */
export function codeData(app: () => string) {
  const live = activeApp(app);
  const state = $state({
    /** The working copy: the active bundle's files until the person edits them. */
    files: {} as Record<string, string>,
    base: undefined as string | undefined,
    selected: undefined as string | undefined,
    dirty: false,
    label: "",
    notice: undefined as string | undefined,
    /** Modules the last deploy declares that the app is not granted: offered for granting, never granted for the person. */
    pending: [] as string[],
  });
  const task = useTask();
  const granting = useTask();

  $effect(() => {
    const bundle = live.bundle;
    const id = live.active?.id;
    if (bundle && id && id !== state.base && !state.dirty) {
      state.files = { ...bundle.files };
      state.base = id;
      if (!state.selected || !(state.selected in state.files)) state.selected = bundle.entry in state.files ? bundle.entry : Object.keys(state.files)[0];
    }
  });

  const names = $derived(
    Object.keys(state.files).sort((a, b) => (a.startsWith("public/") ? 1 : 0) - (b.startsWith("public/") ? 1 : 0) || a.localeCompare(b)),
  );
  const changedNames = $derived(
    live.bundle
      ? [...names.filter((n) => live.bundle!.files[n] !== state.files[n]), ...Object.keys(live.bundle.files).filter((n) => !(n in state.files))]
      : [],
  );

  async function deploy() {
    const bundle = live.bundle;
    if (!bundle || task.busy) return;
    state.notice = undefined;
    state.pending = [];
    await task.run(async () => {
      const result = await api<DeployResult>(
        apiPath`/api/apps/${app()}/deployments`,
        { method: "POST", json: deployBody(bundle, state.label || "edited in the console", { files: state.files }) },
        { revision: "string" },
      );
      state.notice = `Live on every node as ${result.revision}.`;
      state.pending = result.pending ?? [];
      state.dirty = false;
      state.label = "";
      await live.reload();
    });
  }

  const grantPending = () => granting.run(async () => {
    const modules = [...state.pending];
    await api(apiPath`/api/apps/${app()}/grants`, { method: "POST", json: { modules } });
    state.notice = `Granted ${modules.join(", ")}.`;
    state.pending = [];
  });

  return {
    state,
    deploy,
    grantPending,
    get granting() { return granting.busy; },
    get busy() { return task.busy; },
    get bundle() { return live.bundle; },
    get loading() { return live.loading; },
    get error() { return task.failure ?? granting.failure ?? live.error; },
    get names() { return names; },
    get changedNames() { return changedNames; },
    get changed() { return changedNames.length; },
    get content() { return state.selected !== undefined && state.selected in state.files ? state.files[state.selected] : undefined; },
    select(name: string) { state.selected = name; },
    edit(text: string) {
      if (!state.selected) return;
      state.files[state.selected] = text;
      state.dirty = true;
    },
    /** Add an empty file; false when the name is not accepted. */
    add(raw: string): boolean {
      const name = raw.trim().replace(/^\/+/, "");
      if (!name || name in state.files) return false;
      if (!name.endsWith(".luau") && !name.startsWith("public/")) {
        task.fail("Files are Luau modules (*.luau) or static files under public/.");
        return false;
      }
      state.files[name] = "";
      state.selected = name;
      state.dirty = true;
      return true;
    },
    remove(name: string) {
      delete state.files[name];
      if (state.selected === name) state.selected = names.find((n) => n !== name);
      state.dirty = true;
    },
    discard() {
      state.dirty = false;
      state.base = undefined;
    },
  };
}

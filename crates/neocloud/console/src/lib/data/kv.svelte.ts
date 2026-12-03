import { activeApp } from "./active.svelte";
import { apiPath } from "./client";
import { poll } from "./poll.svelte";
import type { KvEntry } from "$lib/types";

/** The key-value page: the namespaces the app owns and the keys of the chosen one. */
export function kvData(app: () => string) {
  const live = activeApp(app);
  // the default namespace, then the named ones the app owns (resources.kv)
  const namespaces = $derived(["", ...Object.keys(live.bundle?.resources?.kv ?? {})]);
  const state = $state({ namespace: "", prefix: "", open: undefined as string | undefined });
  const entries = poll<{ entries: KvEntry[] }>(
    () => `${apiPath`/api/apps/${app()}/kv`}?prefix=${encodeURIComponent(state.prefix)}&namespace=${encodeURIComponent(state.namespace)}`,
    5000,
    { entries: "array" },
  );
  return {
    state,
    get namespaces() { return namespaces; },
    get entries() { return entries.data?.entries ?? []; },
    get loading() { return entries.loading; },
    get error() { return entries.error; },
    toggle(key: string) { state.open = state.open === key ? undefined : key; },
  };
}

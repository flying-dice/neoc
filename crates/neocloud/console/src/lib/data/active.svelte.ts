import { poll } from "./poll.svelte";
import { apiPath } from "./client";
import type { Bundle, Revision } from "$lib/types";

/** An app's revisions and its active revision's bundle, kept fresh. */
export function activeApp(app: () => string) {
  const revisions = poll<{ revisions: Revision[] }>(() => apiPath`/api/apps/${app()}/deployments`, 4000, { revisions: "array" });
  const active = $derived(revisions.data?.revisions.find((r) => r.active));
  const bundle = poll<{ revision: string; bundle: Bundle }>(
    () => (active ? apiPath`/api/apps/${app()}/deployments/${active.id}` : null),
    60_000,
    { revision: "string", bundle: { entry: "string", files: "object", vars: "object", crons: "array", queues: "object" } },
  );
  return {
    get revisions() { return revisions.data?.revisions ?? []; },
    get active() { return active; },
    get bundle() { return bundle.data?.revision === active?.id ? bundle.data?.bundle : undefined; },
    get loading() { return revisions.loading; },
    get error() { return revisions.error ?? bundle.error; },
    reload: () => revisions.reload(),
  };
}

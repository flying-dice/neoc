import { poll } from "./poll.svelte";
import type { Bundle, Revision } from "./types";

/** An app's revisions and its active revision's bundle, kept fresh. */
export function activeApp(app: () => string) {
  const revisions = poll<{ revisions: Revision[] }>(() => `/api/apps/${app()}/deployments`, 4000);
  const active = $derived(revisions.data?.revisions.find((r) => r.active));
  const bundle = poll<{ revision: string; bundle: Bundle }>(() => (active ? `/api/apps/${app()}/deployments/${active.id}` : null), 60_000);
  return {
    get revisions() { return revisions.data?.revisions ?? []; },
    get active() { return active; },
    get bundle() { return bundle.data?.revision === active?.id ? bundle.data?.bundle : undefined; },
    get loading() { return revisions.loading; },
    get error() { return revisions.error ?? bundle.error; },
    reload: () => revisions.reload(),
  };
}

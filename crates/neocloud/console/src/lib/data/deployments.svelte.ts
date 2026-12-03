import { activeApp } from "./active.svelte";
import { toast } from "svelte-sonner";
import { api, apiPath } from "./client";
import { useTask } from "./task.svelte";

/** The deployments page: every revision, and making one live again. */
export function deploymentsData(app: () => string) {
  const live = activeApp(app);
  /** The action is the revision being switched to. */
  const task = useTask<string>();
  return {
    get revisions() { return live.revisions; },
    get loading() { return live.loading; },
    get error() { return task.failure ?? live.error; },
    get busy() { return task.action; },
    /** Roll back; a revision that needs modules the app has lost is held for approval instead, and the revisions list shows it. */
    rollback: (revision: string) => task.run(async () => {
      const result = await api<{ held?: boolean; extra?: string[] }>(apiPath`/api/apps/${app()}/rollback`, { method: "POST", json: { revision } });
      if (result.held) toast.warning(`${revision.slice(0, 8)} needs ${(result.extra ?? []).join(", ")}, which this app has lost: it waits for approval and the live revision keeps running.`);
      await live.reload();
    }, revision),
    /** Grant the modules a held rollback needs, and roll back. */
    accept: (revision: string) => task.run(async () => {
      await api(apiPath`/api/apps/${app()}/rollback`, { method: "POST", json: { revision, accept: true } });
      await live.reload();
    }, revision),
  };
}

import { activeApp } from "./active.svelte";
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
    rollback: (revision: string) => task.run(async () => {
      await api(apiPath`/api/apps/${app()}/rollback`, { method: "POST", json: { revision } });
      await live.reload();
    }, revision),
  };
}

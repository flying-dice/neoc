import { activeApp } from "./active.svelte";
import { toast } from "svelte-sonner";
import { api, apiPath } from "./client";
import { packageFormat } from "./deploy";
import { poll } from "./poll.svelte";
import { useTask } from "./task.svelte";
import type { DeployResult, Platform } from "$lib/types";

/** The deployments page: every revision, and making one live again. */
export function deploymentsData(app: () => string) {
  const live = activeApp(app);
  const platform = poll<Platform>(() => "/api/platform", 10_000);
  /** The action is the revision being switched to. */
  const task = useTask<string>();
  const upload = useTask();
  let notice = $state<string>();
  return {
    get revisions() { return live.revisions; },
    get loading() { return live.loading; },
    get error() { return upload.failure ?? task.failure ?? live.error; },
    get notice() { return notice; },
    get uploading() { return upload.busy; },
    get packageUploads() { return platform.data?.package_uploads === true; },
    get busy() { return task.action; },
    deployPackage: (file: File, label: string) => {
      if (platform.data?.package_uploads !== true) return Promise.resolve(false);
      notice = undefined;
      task.clear();
      return upload.run(async () => {
        const query = new URLSearchParams({ label: label.trim() || file.name });
        const format = await packageFormat(file);
        if (format) query.set("format", format);
        const result = await api<DeployResult>(
          apiPath`/api/apps/${app()}/deployments` + "?" + query,
          { method: "POST", package: file },
          { revision: "string" },
        );
        notice = [
          `Live as ${result.revision}.`,
          result.pending?.length ? `Waiting for module grants: ${result.pending.join(", ")}.` : "",
          result.skipped?.length ? `Skipped files: ${result.skipped.join(", ")}.` : "",
        ].filter(Boolean).join(" ");
        await live.reload();
      });
    },
    /** Roll back; a revision that needs modules the app has lost is held for approval instead, and the revisions list shows it. */
    rollback: (revision: string) => task.run(async () => {
      upload.clear();
      notice = undefined;
      const result = await api<{ held?: boolean; extra?: string[] }>(apiPath`/api/apps/${app()}/rollback`, { method: "POST", json: { revision } });
      if (result.held) toast.warning(`${revision.slice(0, 8)} needs ${(result.extra ?? []).join(", ")}, which this app has lost: it waits for approval and the live revision keeps running.`);
      await live.reload();
    }, revision),
    /** Grant the modules a held rollback needs, and roll back. */
    accept: (revision: string) => task.run(async () => {
      upload.clear();
      notice = undefined;
      await api(apiPath`/api/apps/${app()}/rollback`, { method: "POST", json: { revision, accept: true } });
      await live.reload();
    }, revision),
  };
}

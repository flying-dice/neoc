import { activeApp } from "./active.svelte";
import { api, apiPath } from "./client";
import { poll } from "./poll.svelte";
import { useTask } from "./task.svelte";
import { plural } from "$lib/format";
import type { QueueSnapshot } from "$lib/types";

/** The queues page: pending counts, dead letters, sending a test message and redriving. */
export function queuesData(app: () => string) {
  const live = activeApp(app);
  const queues = poll<QueueSnapshot>(() => apiPath`/api/apps/${app()}/queues`, 2000, { adapter: "string", pending: "object", dead_letters: "array" });
  const names = $derived([...new Set([...Object.keys(live.bundle?.queues ?? {}), ...Object.keys(queues.data?.pending ?? {})])].sort());
  const form = $state({ queue: "", body: '{"task": "resize"}', delay: 0 });
  const state = $state({ notice: undefined as string | undefined });
  const task = useTask();
  $effect(() => { if (!form.queue && names.length) form.queue = names[0]!; });

  return {
    form,
    get names() { return names; },
    get adapter() { return queues.data?.adapter; },
    get pending() { return queues.data?.pending ?? {}; },
    get letters() { return queues.data?.dead_letters ?? []; },
    get maxRetries() { return Object.fromEntries(Object.entries(live.bundle?.queues ?? {}).map(([name, q]) => [name, q.max_retries])); },
    get error() { return task.failure ?? queues.error; },
    get notice() { return state.notice; },
    async send() {
      state.notice = undefined;
      let parsed: unknown;
      try { parsed = JSON.parse(form.body); } catch { parsed = form.body; }
      await task.run(async () => {
        const result = await api<{ id: number }>(apiPath`/api/apps/${app()}/queues/${form.queue}/messages`, { method: "POST", json: { body: parsed, delay: form.delay } }, { id: "number" });
        state.notice = `Sent message ${result.id} to ${form.queue}.`;
        await queues.reload();
      });
    },
    async redrive() {
      await task.run(async () => {
        const result = await api<{ redriven: number }>(apiPath`/api/apps/${app()}/dead-letters/redrive`, { method: "POST" }, { redriven: "number" });
        state.notice = `Redrove ${plural(result.redriven, "message")}.`;
        await queues.reload();
      });
    },
  };
}

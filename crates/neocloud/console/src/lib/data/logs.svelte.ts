import { api, apiPath, errorMessage } from "./client";
import type { LogLine } from "$lib/types";

/** The logs page: the app's log lines from every node, polled, filtered by level, pausable. */
export function logsData(app: () => string) {
  const state = $state({ lines: [] as LogLine[], level: "all", paused: false, failure: undefined as string | undefined });
  let after = 0;

  $effect(() => {
    const target = app();
    const filter = state.level;
    state.lines = [];
    after = 0;
    let stopped = false;
    async function tick() {
      if (state.paused || stopped) return;
      try {
        const query = `after=${after}&limit=500${filter === "all" ? "" : `&level=${filter}`}`;
        const result = await api<{ lines: LogLine[] }>(`${apiPath`/api/apps/${target}/logs`}?${query}`, {}, { lines: "array" });
        if (stopped) return;
        state.failure = undefined;
        if (result.lines.length === 0) return;
        after = result.lines[result.lines.length - 1]!.id;
        state.lines = [...state.lines, ...result.lines].slice(-2000);
      } catch (e) { state.failure = errorMessage(e); }
    }
    void tick();
    const timer = setInterval(tick, 1200);
    return () => { stopped = true; clearInterval(timer); };
  });
  return {
    state,
    clear() { state.lines = []; },
    togglePause() { state.paused = !state.paused; },
  };
}

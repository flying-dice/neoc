import { type Shape, api, errorMessage } from "./client";

/**
 * Fetch a control API path now and every `ms`, while the calling component lives. `path` is re-read reactively;
 * returning null pauses it. `expect` names the fields read from the answer; a different answer is a failure, not a crash.
 */
export function poll<T>(path: () => string | null, ms: number, expect?: Shape) {
  const state = $state({ data: undefined as T | undefined, error: undefined as string | undefined, loading: true });
  let current: string | null = null;
  async function load() {
    const target = current;
    if (!target) return;
    try {
      const data = await api<T>(target, {}, expect);
      if (target === current) { state.data = data; state.error = undefined; }
    } catch (e) {
      if (target === current) state.error = errorMessage(e);
    } finally {
      state.loading = false;
    }
  }
  $effect(() => {
    const next = path();
    if (next !== current) { current = next; state.data = undefined; state.loading = true; }
    void load();
    const timer = setInterval(load, ms);
    return () => clearInterval(timer);
  });
  return {
    get data() { return state.data; },
    get error() { return state.error; },
    get loading() { return state.loading; },
    reload: load,
  };
}

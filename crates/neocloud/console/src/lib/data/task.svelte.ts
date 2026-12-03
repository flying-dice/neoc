import { errorMessage } from "./client";

/**
 * The busy / failure / try-catch-finally every action in a controller repeats. `run` does the work, records what
 * failed in `failure`, and says whether it worked. `Action` names what is in progress when the page tells actions apart.
 */
export function useTask<Action = true>() {
  const state = $state({ action: undefined as Action | undefined, failure: undefined as string | undefined });
  return {
    get busy() { return state.action !== undefined; },
    /** What is in progress, if anything. */
    get action() { return state.action; },
    get failure() { return state.failure; },
    fail(text: string) { state.failure = text; },
    clear() { state.failure = undefined; },
    async run(work: () => Promise<unknown>, action: Action = true as Action): Promise<boolean> {
      state.action = action;
      state.failure = undefined;
      try {
        await work();
        return true;
      } catch (e) {
        state.failure = errorMessage(e);
        return false;
      } finally {
        state.action = undefined;
      }
    },
  };
}

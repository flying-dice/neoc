import type { Bundle } from "$lib/types";

/**
 * What POST /api/apps/<app>/deployments takes: the label and the whole bundle, flattened. Built here only, from the
 * full bundle, so editing one part in the console (files, variables) never drops the others (resources, queues, crons).
 * A live revision with historical named `bindings` keeps them in the body on purpose: the node refuses a new deploy that
 * has them (with how to move to `resource_allowlist`), and dropping them instead would break the app's `bind` calls.
 */
export const deployBody = (bundle: Bundle, label: string, changes: Partial<Pick<Bundle, "files" | "vars">> = {}) => ({ ...bundle, ...changes, label });

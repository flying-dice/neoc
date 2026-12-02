import type { Bundle } from "$lib/types";

/**
 * What POST /api/apps/<app>/deployments takes: the label and the whole bundle, flattened. Built here only, from the
 * full bundle, so editing one part in the console (files, variables) never drops the others (resources, bindings, queues, crons).
 */
export const deployBody = (bundle: Bundle, label: string, changes: Partial<Pick<Bundle, "files" | "vars">> = {}) => ({ ...bundle, ...changes, label });

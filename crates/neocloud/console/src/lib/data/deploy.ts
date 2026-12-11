import type { Bundle } from "$lib/types";

/**
 * What POST /api/apps/<app>/deployments takes: the label and the whole bundle, flattened. Built here only, from the
 * full bundle, so editing one part in the console (files, variables) never drops the others (resources, queues, crons).
 * A live revision with historical named `bindings` keeps them in the body on purpose: the node refuses a new deploy that
 * has them (with how to move to `resource_allowlist`), and dropping them instead would break the app's `bind` calls.
 */
export const deployBody = (bundle: Bundle, label: string, changes: Partial<Pick<Bundle, "files" | "vars">> = {}) => ({ ...bundle, ...changes, label });

/** An open package must have its advertised archive signature. Otherwise the API may read it as a Luau bundle. */
export async function packageFormat(file: File): Promise<"ntar" | undefined> {
  const name = file.name.toLowerCase();
  if (name.endsWith(".app.ntar") || name.endsWith(".app.ntar.gz")) return "ntar";
  if (name.endsWith(".luau")) return undefined;
  const header = new Uint8Array(await file.slice(0, 4).arrayBuffer());
  if (name.endsWith(".zip") && header[0] === 0x50 && header[1] === 0x4b && header[2] === 3 && header[3] === 4) return undefined;
  if (name.endsWith(".tar.gz") && header[0] === 0x1f && header[1] === 0x8b) return undefined;
  throw new Error("Choose a valid ZIP, tar.gz, Luau bundle, or sealed .app.ntar package.");
}

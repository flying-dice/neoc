import type { ModuleGroup, ModuleView } from "$lib/types";

/** The groups whose modules match every word of the query, in name or summary; an empty query keeps everything. */
export function filterGroups(groups: ModuleGroup[], query: string): ModuleGroup[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return groups;
  const hit = (m: ModuleView) => {
    const text = `${m.module} ${m.summary}`.toLowerCase();
    return words.every((w) => text.includes(w));
  };
  return groups.map((g) => ({ ...g, modules: g.modules.filter(hit) })).filter((g) => g.modules.length > 0);
}

/** The modules in the order they are shown, for arrow-key navigation. */
export const flatModules = (groups: ModuleGroup[]): ModuleView[] => groups.flatMap((g) => g.modules);

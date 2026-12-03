import type { Grants, ModuleGroup, ModuleKind, ModuleView, OfferedModule } from "$lib/types";

/** The groups in the order the Environment page shows them. */
const kinds: { kind: ModuleKind; title: string }[] = [
  { kind: "platform", title: "Platform" },
  { kind: "std", title: "Standard" },
  { kind: "lib", title: "Library" },
  { kind: "vnd", title: "Vendor" },
  { kind: "native", title: "Native" },
];

/** What a switch shows: the stored grants with the person's not-yet-confirmed toggles laid over them. */
export const effectiveGranted = (granted: string[], optimistic: Record<string, boolean>): Set<string> => {
  const set = new Set(granted);
  for (const [module, on] of Object.entries(optimistic)) {
    if (on) set.add(module);
    else set.delete(module);
  }
  return set;
};

/** Every offered module in its kind's group, each with its switch state and whether the app declares it. */
export function moduleGroups(offered: OfferedModule[], declared: string[], on: Set<string>): ModuleGroup[] {
  const asked = new Set(declared);
  const view = (m: OfferedModule): ModuleView => ({ ...m, on: on.has(m.module), requested: asked.has(m.module) });
  return kinds
    .map(({ kind, title }) => ({ kind, title, modules: offered.filter((m) => m.kind === kind).map(view) }))
    .filter((group) => group.modules.length > 0);
}

/** What the card lists: the granted modules and the declared ones still off, in kind order. */
export const listedModules = (groups: ModuleGroup[]): ModuleView[] => groups.flatMap((g) => g.modules).filter((m) => m.on || m.requested);

/** What the Add module dialog offers: every module the card does not already list, still by kind. */
export const availableGroups = (groups: ModuleGroup[]): ModuleGroup[] =>
  groups.map((g) => ({ ...g, modules: g.modules.filter((m) => !m.on && !m.requested) })).filter((g) => g.modules.length > 0);

/** The declared modules whose switch is off, in declared order. */
export const pendingModules = (declared: string[], on: Set<string>) => declared.filter((m) => !on.has(m));

/** Module name to its summary, to describe a module the page only knows by name. */
export const summariesOf = (grants: Grants | undefined): Record<string, string> =>
  Object.fromEntries((grants?.offered ?? []).map((m) => [m.module, m.summary]));

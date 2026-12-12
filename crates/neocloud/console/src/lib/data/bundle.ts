import { splitApp } from "$lib/links";
import type { BindingEntry, Bundle, Glance, Grant, Project, ResourceEntry, Share } from "$lib/types";

/** Who a resource is shared with, in words. */
function sharingText(share: Share | undefined, access: Grant["access"]): string {
  if (share === undefined) return "private";
  const who = share === "*" ? "shared with every app" : `shared with ${share.join(", ")}`;
  return access === "read" ? `${who}, read-only` : who;
}

/** The revision’s declared KV namespaces, SQL databases, queues and exports. */
export const resourcesOf = (bundle: Bundle | undefined): ResourceEntry[] => [
  ...Object.entries(bundle?.resources?.kv ?? {}).map(([name, g]) => ({ kind: "kv", name, sharing: sharingText(g.share, g.access) })),
  ...Object.entries(bundle?.resources?.sql ?? {}).map(([name, g]) => ({ kind: "sql", name, sharing: sharingText(g.share, g.access) })),
  ...Object.entries(bundle?.queues ?? {}).map(([name, q]) => ({ kind: "queue", name, sharing: sharingText(q.share, "write") })),
  ...Object.entries(bundle?.exports ?? {}).map(([name, f]) => ({ kind: "ipc", name, sharing: sharingText(f.share, "write") })),
];

/** The resources the revision reaches by name; a target without `owner/` is the app's own. Owners are bare names, as
 * written, in the app's namespace. */
export const bindingsOf = (bundle: Bundle | undefined, app: string): BindingEntry[] =>
  Object.entries(bundle?.bindings ?? {}).map(([name, b]) => {
    const kind = b.kv !== undefined ? "kv" : b.queue !== undefined ? "queue" : "sql";
    const target = b.kv ?? b.queue ?? b.sql ?? "";
    const [owner, resource] = target.includes("/") ? target.split("/", 2) : [splitApp(app)[1], target];
    return { name, kind, owner, resource: resource ?? "" };
  });

/** The project at a glance: the revision's files, variables, queues and crons, and the project's data counts. */
export function glanceOf(bundle: Bundle | undefined, project: Project | undefined): Glance {
  const files = Object.keys(bundle?.files ?? {});
  return {
    modules: files.filter((f) => f.endsWith(".luau")).length,
    assets: files.filter((f) => f.startsWith("public/")).length,
    keys: project?.kv ?? 0,
    tables: project?.tables ?? 0,
    vars: Object.keys(bundle?.vars ?? {}).length,
    secrets: project?.secrets ?? 0,
    queues: Object.keys(bundle?.queues ?? {}),
    crons: bundle?.crons ?? [],
  };
}

/** The projects as `/api/projects` lists them, each with its qualified `app` and `namespace`: a node from before
 * namespaces (in a rolling upgrade, say) sends neither, and its apps are the default namespace's, named by `name`. */
export const projectRows = (projects: Project[] | undefined): Project[] | undefined =>
  projects?.map((p) => ({ ...p, app: p.app ?? p.name, namespace: p.namespace ?? "" }));

import { type NamespaceListener, listeners } from "$lib/data/listeners.svelte";
/** The sections of a project, in navigation order: the one list the router, the sidebar and the breadcrumb all read. */
export const sections = [
  { id: "overview", title: "Overview", group: "Build" },
  { id: "code", title: "Code", group: "Build" },
  { id: "deployments", title: "Deployments", group: "Build" },
  { id: "releases", title: "Releases", group: "Build" },
  { id: "environment", title: "Environment", group: "Build" },
  { id: "kv", title: "Key-value", group: "Data" },
  { id: "sql", title: "SQL", group: "Data" },
  { id: "queues", title: "Queues", group: "Activity" },
  { id: "logs", title: "Logs", group: "Activity" },
] as const;

export type Section = (typeof sections)[number]["id"];
type SectionGroup = (typeof sections)[number]["group"];
export const sectionGroups: SectionGroup[] = ["Build", "Data", "Activity"];
export const sectionTitle = Object.fromEntries(sections.map((s) => [s.id, s.title])) as Record<Section, string>;
export const isSection = (value: string): value is Section => sections.some((s) => s.id === value);

export const projectsHref = "#/";
export const clusterHref = "#/cluster";
const adaptersHref = "#/adapters";
/** A project's page, by the app's qualified name. */
export const projectHref = (app: string, section?: Section) => `#/p/${app}${section && section !== "overview" ? `/${section}` : ""}`;

/** The node-wide pages after Projects. */
export const consolePages = [
  { page: "cluster", title: "Cluster", href: clusterHref },
  { page: "adapters", title: "Adapters", href: adaptersHref },
] as const;
export type ConsolePage = (typeof consolePages)[number]["page"];

/** An app's namespace (`""` for the default) and its bare name, from its qualified name. */
export const splitApp = (app: string): [string, string] => {
  const at = app.indexOf("~");
  return at < 0 ? ["", app] : [app.slice(0, at), app.slice(at + 1)];
};

/** The app `name` (bare, as an app writes it) means from `app`: `name` in `app`'s namespace. */
export const sibling = (app: string, name: string) => {
  const [namespace] = splitApp(app);
  return namespace ? `${namespace}~${name}` : name;
};

/** A namespaced app's own listener, `undefined` when its namespace has none; `null` while the console doesn't know yet. */
const listenerOf = (namespace: string): NamespaceListener | undefined | null => {
  if (!listeners.known) return null;
  return Object.hasOwn(listeners.byNamespace, namespace) ? listeners.byNamespace[namespace] : undefined;
};

/** Where an app answers: `/apps/<app>/`, or one revision's preview `/apps/<app>@<revision>/`, on this node's main
 * listener (`<app>` qualified for a namespaced app). A namespaced app whose namespace has a listener of its own opens
 * there by its bare name, so its own absolute links stay in its namespace: at the listener's public URL, or else over
 * plain HTTP (what the listener speaks) on the host the console was loaded from, at the listener's port. `undefined`
 * (no link yet) for a namespaced app until the console knows the node's listeners. */
export const appUrl = (app: string, revision?: string): string | undefined => {
  const [namespace, name] = splitApp(app);
  const listener = namespace ? listenerOf(namespace) : undefined;
  if (listener === null) return undefined;
  const path = (who: string) => `/apps/${who}${revision ? `@${revision}` : ""}/`;
  if (!listener) return path(app);
  return `${listener.url ?? `http://${window.location.hostname}:${listener.port}`}${path(name)}`;
};

export type Route =
  | { page: "projects" }
  | { [P in ConsolePage]: { page: P } }[ConsolePage]
  | { page: "project"; app: string; section: Section };

/** The host name an app answers at, as text for the Endpoints card: `<app>.<domain>` on the main listener, a namespaced
 * app's bare name at its listener's port or public URL, and `undefined` when it has none (only a qualified path reaches
 * it) or the console doesn't know yet. */
export const appHost = (app: string): string | undefined => {
  const [namespace, name] = splitApp(app);
  if (!namespace) return `http://${name}.<app-domain>/`;
  const listener = listenerOf(namespace);
  if (!listener) return undefined;
  return listener.url ? `${listener.url}/apps/${name}/` : `http://${name}.<app-domain>:${listener.port}/`;
};

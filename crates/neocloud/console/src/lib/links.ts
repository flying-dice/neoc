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

/** Where an app answers on a node's main listener: `/apps/<app>/`, or one revision's preview `/apps/<app>@<revision>/`
 * (`<app>` qualified: the main listener reaches a namespaced app at `/apps/<namespace>~<name>/`). */
export const appUrl = (app: string, revision?: string) => `/apps/${app}${revision ? `@${revision}` : ""}/`;

export type Route =
  | { page: "projects" }
  | { [P in ConsolePage]: { page: P } }[ConsolePage]
  | { page: "project"; app: string; section: Section };

export type Section = "overview" | "code" | "deployments" | "environment" | "kv" | "sql" | "queues" | "logs";
export type Route =
  | { page: "projects" }
  | { page: "cluster" }
  | { page: "adapters" }
  | { page: "project"; app: string; section: Section };

const sections = new Set<string>(["code", "deployments", "environment", "kv", "sql", "queues", "logs"]);

/** `#/` projects, `#/cluster`, `#/adapters`, `#/p/<app>[/<section>]` a project. */
export function parseRoute(hash: string): Route {
  if (hash === "#/cluster") return { page: "cluster" };
  if (hash === "#/adapters") return { page: "adapters" };
  const match = /^#\/p\/([a-z0-9-]+)(?:\/([a-z]+))?/.exec(hash);
  if (!match) return { page: "projects" };
  const section = match[2] && sections.has(match[2]) ? (match[2] as Section) : "overview";
  return { page: "project", app: match[1]!, section };
}

class Router {
  hash = $state(window.location.hash);
  route = $derived(parseRoute(this.hash));
  constructor() {
    window.addEventListener("hashchange", () => (this.hash = window.location.hash));
  }
}

export const router = new Router();

export const projectsHref = "#/";
export const projectHref = (app: string, section?: Section) => `#/p/${app}${section && section !== "overview" ? `/${section}` : ""}`;

export const sectionTitle: Record<Section, string> = {
  overview: "Overview", code: "Code", deployments: "Deployments", environment: "Environment",
  kv: "Key-value", sql: "SQL", queues: "Queues", logs: "Logs",
};

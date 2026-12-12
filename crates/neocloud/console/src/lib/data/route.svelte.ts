import { type Route, consolePages, isSection } from "$lib/links";

/** `#/` projects (also what an unknown path or section falls back to), `#/cluster`, `#/adapters`, `#/p/<app>[/<section>]` a project
 * (`<app>` is its qualified name: `<namespace>~<name>` for an app in a namespace). */
function parseRoute(hash: string): Route {
  const consolePage = consolePages.find((p) => p.href === hash);
  if (consolePage) return { page: consolePage.page };
  const match = /^#\/p\/((?:[a-z][a-z0-9]{0,15}~)?[a-z0-9-]+)(?:\/([a-z]+))?\/?$/.exec(hash);
  if (!match) return { page: "projects" };
  const section = match[2] ?? "overview";
  return isSection(section) ? { page: "project", app: match[1]!, section } : { page: "projects" };
}

class Router {
  hash = $state(window.location.hash);
  route = $derived(parseRoute(this.hash));
  constructor() {
    window.addEventListener("hashchange", () => (this.hash = window.location.hash));
  }
}

export const router = new Router();

/** Go to a `#/…` link. */
export const navigate = (href: string) => { window.location.hash = href; };

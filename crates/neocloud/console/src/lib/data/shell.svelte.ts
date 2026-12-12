import { auth } from "./auth.svelte";
import { projectRows } from "./bundle";
import { listeners } from "./listeners.svelte";
import { token } from "./client";
import { poll } from "./poll.svelte";
import { router } from "./route.svelte";
import { resetSettings, settings, updateSettings } from "./settings.svelte";
import { plural } from "$lib/format";
import type { Cluster, Platform, Project } from "$lib/types";

/** What the sidebar and the header show: the route, the open project's revision, the cluster's health, the token and settings. */
export function shellData() {
  const route = $derived(router.route);
  const app = $derived(route.page === "project" ? route.app : null);
  const projects = poll<{ projects: Project[] }>(() => (app ? "/api/projects" : null), 10_000, { projects: "array" });
  const cluster = poll<Cluster>(() => "/api/cluster", 5000, { nodes: "array" });
  const platform = poll<Platform>(() => "/api/platform", 10_000);
  $effect(() => {
    // only a node that lists its listeners can say a namespace has none: without the list, namespaced links wait
    const listed = platform.data?.namespaces;
    // a failed poll fails closed too: the node may have been restarted with other listeners since the last answer
    const known = !platform.error && typeof listed === "object" && listed !== null && !Array.isArray(listed);
    listeners.byNamespace = known ? listed : {};
    listeners.known = known;
  });
  const healthy = $derived(cluster.data?.nodes.filter((n) => n.healthy).length ?? 0);
  const total = $derived(cluster.data?.nodes.length ?? 0);
  return {
    get route() { return route; },
    get revision() { return projectRows(projects.data?.projects)?.find((p) => p.app === app)?.revision; },
    get healthy() { return healthy; },
    get unreachable() { return Boolean(cluster.error); },
    get status() {
      return cluster.error ? "Unreachable" : !cluster.data ? "Connecting…" : `${healthy}/${plural(total, "node")} ready`;
    },
    settings,
    updateSettings,
    resetSettings,
    get tokenNeeded() { return auth.needed; },
    setTokenNeeded(open: boolean) { auth.needed = open; },
    get token() { return token.get(); },
    saveToken(value: string) {
      token.set(value);
      auth.needed = false;
      window.location.reload();
    },
    forgetToken() { token.set(""); },
  };
}

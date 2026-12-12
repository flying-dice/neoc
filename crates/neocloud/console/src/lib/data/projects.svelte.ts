import { api, apiPath } from "./client";
import { nodeView } from "./nodes";
import { poll } from "./poll.svelte";
import { navigate } from "./route.svelte";
import { projectRows } from "./bundle";
import { projectView, sourceKindView } from "./sources";
import { useTask } from "./task.svelte";
import { projectHref } from "$lib/links";
import type { Cluster, NewSource, Project, SourceKind } from "$lib/types";

/** The release hosts every node offers, shown while `/api/sources` loads so the Add project choice is never empty. */
const defaultKinds: SourceKind[] = [{ kind: "github", title: "GitHub Releases" }, { kind: "gitlab", title: "GitLab Releases" }];

/** The projects page: the cluster's nodes, the projects (searchable), and creating or adding one. */
export function projectsData() {
  const cluster = poll<Cluster>(() => "/api/cluster", 3000, { nodes: "array" });
  const projects = poll<{ projects: Project[] }>(() => "/api/projects", 5000, { projects: "array" });
  const templates = poll<{ templates: string[] }>(() => "/api/templates", 60_000, { templates: "array" });
  const kinds = poll<{ kinds: SourceKind[] }>(() => "/api/sources", 60_000, { kinds: "array" });
  const creating = useTask();
  const adding = useTask();

  const state = $state({ query: "" });
  const nodes = $derived(cluster.data?.nodes.map(nodeView));
  const shown = $derived(
    projectRows(projects.data?.projects)
      ?.filter((p) => p.app.includes(state.query.trim().toLowerCase()))
      .map(projectView),
  );

  return {
    state,
    get nodes() { return nodes; },
    get clusterError() { return cluster.error; },
    get count() { return projects.data?.projects.length; },
    get shown() { return shown; },
    get error() { return projects.error; },
    get templates() { return templates.data?.templates ?? ["hello"]; },
    get kinds() { return (kinds.data?.kinds ?? defaultKinds).map(sourceKindView); },
    get creating() { return creating.busy; },
    get createFailure() { return creating.failure; },
    get adding() { return adding.busy; },
    get addFailure() { return adding.failure; },
    /** Forget the last try's failure: the Add project dialog opens, or goes back to its choice, without it. */
    clearFailures() {
      creating.clear();
      adding.clear();
    },
    async create(name: string, template: string) {
      const created = await creating.run(() => api(apiPath`/api/apps/${name}/init`, { method: "POST", json: { template } }));
      if (created) navigate(projectHref(name, "code"));
    },
    /** Add an app from release archives: it joins the catalog (live at once with auto-deploy), then its Releases page opens. */
    async addFromReleases(source: NewSource): Promise<boolean> {
      const added = await adding.run(() => api(apiPath`/api/apps/${source.name}/source`, {
        method: "PUT",
        json: { kind: source.kind, url: source.host, location: source.location, token: source.token || undefined, asset: source.asset, auto_deploy: source.autoDeploy },
      }));
      if (added) navigate(projectHref(source.name, "releases"));
      return added;
    },
  };
}

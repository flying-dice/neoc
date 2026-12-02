import { poll } from "./poll.svelte";
import { nodeView } from "./nodes";
import type { Cluster, Platform } from "$lib/types";

/** The cluster page: the nodes and what the node serving the console is configured with. */
export function clusterData() {
  const cluster = poll<Cluster>(() => "/api/cluster", 3000, { served_by: "string", nodes: "array" });
  const platform = poll<Platform>(() => "/api/platform", 15_000, { adapters: "object", modules: { platform: "array", library: "array" }, limits: "object", security: "object" });
  const nodes = $derived(cluster.data?.nodes.map(nodeView));
  return {
    get nodes() { return nodes; },
    get servedBy() { return cluster.data?.served_by; },
    get error() { return cluster.error; },
    get platform() { return platform.data; },
    get loading() { return !cluster.data && !cluster.error; },
  };
}

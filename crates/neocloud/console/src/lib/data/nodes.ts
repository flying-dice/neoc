import type { ClusterNode, NodeView } from "$lib/types";

/** `notes@41b7d0e9` is a preview of `notes`; `notes` is the live app. The cluster API keys loaded apps this way. */
const appOf = (key: string) => key.split("@")[0]!;

/** A node as the pages show it: its loaded apps as a list (with the app each belongs to) and its memory summed. */
export function nodeView(node: ClusterNode): NodeView {
  const apps = Object.entries(node.loaded).map(([key, app]) => ({ key, app: appOf(key), ...app }));
  return {
    name: node.name,
    healthy: node.healthy,
    heartbeat_age_secs: node.heartbeat_age_secs,
    memory_bytes: apps.reduce((sum, app) => sum + app.memory_bytes, 0),
    apps,
    native: node.native ?? [],
  };
}

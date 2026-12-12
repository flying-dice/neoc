/** One namespace's own listener as `/api/platform` gives it: the port it is bound to, and its public URL when it has one. */
export type NamespaceListener = { port: number; url: string | null };

/** This node's namespaces' own listeners (`/api/platform`'s `namespaces`), kept by the shell and read by the links that
 * open an app, so a namespaced app opens on its listener, where its own absolute links stay. */
export const listeners = $state<{ byNamespace: Record<string, NamespaceListener>; known: boolean }>({
  byNamespace: {},
  // until `/api/platform` has answered, nobody can tell where a namespaced app opens
  known: false,
});

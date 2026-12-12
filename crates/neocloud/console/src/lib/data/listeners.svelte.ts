/** The ports this node's namespaces' own listeners are bound to (`/api/platform`'s `namespaces`), kept by the shell and
 * read by the links that open an app, so a namespaced app opens on its listener, where its own absolute links stay. */
export const listeners = $state<{ ports: Record<string, number> }>({ ports: {} });

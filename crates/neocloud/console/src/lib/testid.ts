/**
 * The stable part of a `data-testid` made from an identifier (an app, a module, a tag, a revision id).
 * Never pass display text or an index: `slug("neocloud:kv")` is `neocloud-kv`, `slug("v1.2.0")` is `v1-2-0`.
 */
export const slug = (id: string): string => id.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");

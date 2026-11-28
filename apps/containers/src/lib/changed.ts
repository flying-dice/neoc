import { untrack } from 'svelte'

/**
 * Whether what a form holds differs from what it held when it opened, as a function to call where it is read: leaving a
 * form with something changed asks first. Keys that only keep rows apart are part of what is compared, and a row added
 * then taken out again is the same as none.
 */
export function watching(read: () => unknown): () => boolean {
  const first = untrack(() => JSON.stringify(read()))
  return () => JSON.stringify(read()) !== first
}

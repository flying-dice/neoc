import { fileURLToPath } from 'node:url'
import type { Plugin } from 'vite'

const STUB = fileURLToPath(new URL('./src/lib/noServiceWorker.ts', import.meta.url))

/**
 * Keep the page working in the host's sandboxed frame (`sandbox="allow-scripts allow-forms"`, an opaque origin):
 * Framework7's core service-worker module reads `navigator.serviceWorker`, which throws there, so this app's build uses
 * `src/lib/noServiceWorker.ts` in its place. Nothing else of Framework7 the page uses touches storage, cookies or
 * service workers (its form-data and router-history storage are off). Scoped to this app's builds only.
 */
export function sandboxSafeFramework7(): Plugin {
  return {
    name: 'services:sandbox-safe-framework7',
    enforce: 'pre',
    resolveId(source, importer) {
      if (importer?.includes('framework7') && /modules\/service-worker\/service-worker\.js$/.test(source)) return STUB
      return null
    }
  }
}

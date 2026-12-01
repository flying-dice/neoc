/**
 * Framework7's service-worker module, for a page that has none: the host frames an app in a sandbox without
 * `allow-same-origin`, where merely reading `navigator.serviceWorker` throws a SecurityError, and Framework7's own module
 * reads it as the app is created. `vite.sandbox.ts` puts this in its place; the app's `serviceWorker` stays empty.
 */
type SwApp = { serviceWorker?: unknown }

const refused = (): Promise<never> => Promise.reject(new Error('This page runs in a sandboxed frame: it has no service worker.'))

export default {
  name: 'sw',
  params: { serviceWorker: {} },
  create(this: SwApp): void {
    this.serviceWorker = { container: undefined, registrations: [], register: refused, unregister: () => Promise.resolve() }
  }
}

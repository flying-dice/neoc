/**
 * The built page as the host serves it, for the sandbox check (`sandbox.ui.ts`): `dist/static/` with the host's page
 * policy (crates/vos-http/src/apps.rs `page_csp`: `sandbox allow-scripts allow-forms`, scripts from the page's own
 * origin only), `/apps/bridge.js` as the bridge stand-in (`ui/stub.ts`, bundled), and `/host.html`, a page that frames
 * the app as the shell does (client/src/organisms/AppFrame.svelte: `<iframe sandbox="allow-scripts allow-forms">`).
 * The frame's origin is opaque, as in the host: storage, cookies and service workers are refused there.
 */
import { join, normalize } from 'node:path'

const ROOT = join(import.meta.dir, '..')
const STATIC = join(ROOT, 'dist/static')
const PORT = Number(process.env.SERVICES_SANDBOX_PORT ?? 5674)
/** The host's page policy, as `page_csp` writes it for an app with no resource domains. */
const CSP =
  "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; " +
  "media-src 'self' data: blob:; font-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'self'; " +
  'sandbox allow-scripts allow-forms'

const built = await Bun.build({ entrypoints: [join(import.meta.dir, 'stub.ts')], target: 'browser' })
if (!built.success) throw new AggregateError(built.logs, 'the bridge stand-in did not build')
const bridge = await built.outputs[0]!.text()

const host = (query: string): string =>
  `<!doctype html><html><head><meta charset="utf-8"><title>Host</title>
<style>html,body{margin:0;height:100%}iframe{display:block;width:100%;height:100%;border:0}</style></head>
<body><iframe id="app" title="Services" sandbox="allow-scripts allow-forms" src="/index.html${query}"></iframe></body></html>`

Bun.serve({
  port: PORT,
  async fetch(request) {
    const url = new URL(request.url)
    if (url.pathname === '/host.html') return new Response(host(url.search), { headers: { 'content-type': 'text/html' } })
    if (url.pathname === '/apps/bridge.js') return new Response(bridge, { headers: { 'content-type': 'text/javascript', 'content-security-policy': CSP } })
    const path = normalize(join(STATIC, url.pathname === '/' ? 'index.html' : url.pathname))
    const file = Bun.file(path)
    if (!path.startsWith(STATIC) || !(await file.exists())) return new Response('not found', { status: 404 })
    // a sandboxed frame's module scripts come with `Origin: null`: the host lets its own files through for it
    return new Response(file, { headers: { 'content-security-policy': CSP, 'access-control-allow-origin': '*' } })
  }
})
console.log(`sandbox server on http://localhost:${PORT}/host.html`)

import { vos } from '@vos/vite-plugin'
import { defaultClientConditions, defineConfig, type Plugin } from 'vite'

/**
 * The page is built with uikit-lit, not the vos kit: keep the host's bridge (`/apps/bridge.js`, the globals `RPC` and
 * `vos`) and leave out the vos kit's stylesheet and script that `vos()` puts into every page, so that nothing of its
 * styles reaches this frame.
 */
function withoutKit(): Plugin {
  return {
    name: 'skills:without-kit',
    transformIndexHtml: {
      order: 'post',
      handler: (html) => {
        return html.replace(/\s*<link[^>]*href="\/kit\/[^"]*"[^>]*>/g, '').replace(/\s*<script[^>]*src="\/kit\/[^"]*"[^>]*><\/script>/g, '')
      }
    }
  }
}

/**
 * uikit-lit is a git dependency with no built `dist/`: its `source` export condition hands Vite the TypeScript, which
 * Vite compiles with the kit's own tsconfig (`useDefineForClassFields: false`, which Lit's reactive properties need).
 * Its fonts are bundled as files of this page (`new URL(…, import.meta.url)` in the kit), so they load under the
 * host's `font-src 'self'`.
 */
export const uikitResolve = { conditions: ['source', ...defaultClientConditions] }

// `vos()` reads package.json (what the app is) and openrpc.json (its API), writes their types into types/ (nothing it
// generates runs), puts the host's tags into the page, and builds the app ref into dist/.
export default defineConfig({
  resolve: uikitResolve,
  plugins: [vos(), withoutKit()]
})

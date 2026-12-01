import { vos } from '@vos/vite-plugin'
import { defaultClientConditions, defineConfig, type Plugin, type UserConfig } from 'vite'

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
 * uikit-lit is a git dependency with no built `dist/`: its `source` export condition hands Vite the TypeScript. Its
 * fonts are bundled as files of this page (`new URL(…, import.meta.url)` in the kit), so they load under the host's
 * `font-src 'self'`.
 *
 * Lit's reactive properties need `useDefineForClassFields: false`, but Vite does not read the tsconfig of a file inside
 * node_modules: from the git install the kit's class fields would be defined on each instance, shadowing Lit's
 * accessors, so views never update and lists stay empty (a linked kit, outside node_modules, hid this). The `oxc`
 * options are that tsconfig setting for every file, and the dev server serves the kit through that transform instead
 * of pre-bundling it.
 */
export const uikit = {
  resolve: { conditions: ['source', ...defaultClientConditions] },
  oxc: { assumptions: { setPublicClassFields: true }, typescript: { removeClassFieldsWithoutInitializer: true } },
  optimizeDeps: { exclude: ['uikit-lit'] }
} satisfies UserConfig

// `vos()` reads package.json (what the app is) and openrpc.json (its API), writes their types into types/ (nothing it
// generates runs), puts the host's tags into the page, and builds the app ref into dist/.
export default defineConfig({
  ...uikit,
  plugins: [vos(), withoutKit()]
})
